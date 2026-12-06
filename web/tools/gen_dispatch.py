#!/usr/bin/env python3
"""Produit web/src/dispatch.rs : l'aiguillage des commandes de l'appli.

La liste des commandes est celle de l'appli de bureau
(`tauri::generate_handler![...]` dans app/src-tauri/src/main.rs), avec leurs
signatures lues dans chaque module. Une commande qui a une version web dans
web/src/overrides.rs prend celle-ci.

À relancer après une mise à jour de l'appli de bureau :

    python3 web/tools/gen_dispatch.py

`--check` vérifie seulement que web/src/dispatch.rs est à jour (CI).
"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
APP = ROOT / "app" / "src-tauri" / "src"
WEB = ROOT / "web" / "src"
OUT = WEB / "dispatch.rs"

COMMAND = re.compile(
    r"#\[tauri::command([^\]]*)\]\s*pub\s+(async\s+)?fn\s+(\w+)\s*(?:<[^>]*>)?\s*"
    r"\((.*?)\)\s*(?:->\s*([^{]*))?\{",
    re.S,
)


def camel(name: str) -> str:
    """Nom d'argument tel que Tauri l'attend de l'interface (camelCase)."""
    head, *rest = name.split("_")
    return head + "".join(p[:1].upper() + p[1:] for p in rest)


def split_params(text: str) -> list[tuple[str, str]]:
    params, depth, current = [], 0, ""
    for ch in text:
        if ch in "<([":
            depth += 1
        elif ch in ">)]":
            depth -= 1
        if ch == "," and depth == 0:
            params.append(current)
            current = ""
        else:
            current += ch
    params.append(current)
    out = []
    for p in params:
        p = " ".join(p.split())
        if not p:
            continue
        name, _, ty = p.partition(":")
        out.append((name.strip().removeprefix("mut "), ty.strip()))
    return out


def commands_of(path: pathlib.Path) -> dict[str, dict]:
    text = path.read_text(encoding="utf-8")
    found = {}
    for m in COMMAND.finditer(text):
        attr, is_async, name, params, ret = m.groups()
        if "rename_all" in attr:
            sys.exit(f"{path.name}::{name} : rename_all n'est pas géré par ce script")
        found[name] = {
            "async": bool(is_async),
            "params": split_params(params),
            "ret": " ".join((ret or "()").split()),
        }
    return found


def handler_list() -> list[tuple[str, str]]:
    text = (APP / "main.rs").read_text(encoding="utf-8")
    block = re.search(r"generate_handler!\[(.*?)\]", text, re.S)
    if not block:
        sys.exit("generate_handler! introuvable dans main.rs")
    out = []
    for entry in block.group(1).split(","):
        entry = entry.strip()
        if entry:
            module, _, name = entry.partition("::")
            out.append((module, name))
    return out


def generate() -> str:
    overrides = commands_of(WEB / "overrides.rs")
    modules: dict[str, dict] = {}
    lines = [
        "// @generated par web/tools/gen_dispatch.py : ne pas modifier à la main.",
        "//! Aiguillage des commandes de l'appli (mêmes noms que l'appli de bureau).",
        "",
        "#![allow(clippy::redundant_closure)]",
        "",
        "use serde_json::Value;",
        "",
        "use crate::rpc::{arg, blocking, plain, res, Cx, Failure, Reply};",
        "",
    ]
    handlers = handler_list()
    names = [n for _, n in handlers]
    unused = sorted(set(overrides) - set(names))
    if unused:
        sys.exit(f"overrides.rs : commandes inconnues de l'appli : {', '.join(unused)}")
    lines.append("/// Toutes les commandes connues.")
    lines.append("#[allow(dead_code)]")
    lines.append("pub const COMMANDS: &[&str] = &[")
    lines += [f'    "{n}",' for n in names]
    lines.append("];")
    lines.append("")
    lines.append("pub async fn dispatch(name: &str, args: Value, cx: &Cx) -> Reply {")
    lines.append("    let _ = &args;")
    lines.append("    match name {")
    for module, name in handlers:
        if name in overrides:
            sig, target = overrides[name], f"crate::overrides::{name}"
        else:
            if module not in modules:
                modules[module] = commands_of(APP / f"{module}.rs")
            sig = modules[module].get(name)
            if sig is None:
                sys.exit(f"{module}::{name} introuvable")
            target = f"crate::{module}::{name}"
        call_args, prelude = [], []
        for pname, ty in sig["params"]:
            if "State<" in ty:
                prelude.append(f"let a_{pname} = cx.state();")
                call_args.append(f"a_{pname}")
            elif ty in ("tauri::AppHandle", "AppHandle"):
                prelude.append(f"let a_{pname} = cx.app();")
                call_args.append(f"a_{pname}")
            elif "Window" in ty:
                sys.exit(f"{name} : paramètre fenêtre {ty} : ajoute une version web dans overrides.rs")
            else:
                var = f"a_{pname}"
                prelude.append(f'let {var} = arg(&args, "{camel(pname)}")?;')
                call_args.append(var)
        call = f"{target}({', '.join(call_args)})"
        wrap = "res" if sig["ret"].startswith(("CommandResult<", "Result<")) else "plain"
        lines.append(f'        "{name}" => {{')
        for p in prelude:
            lines.append(f"            {p}")
        if sig["async"]:
            lines.append(f"            {wrap}({call}.await)")
        else:
            lines.append(f"            {wrap}(blocking(move || {call}).await?)")
        lines.append("        }")
    lines.append("        _ => Err(Failure::Unknown),")
    lines.append("    }")
    lines.append("}")
    lines.append("")
    return "\n".join(lines)


def main() -> None:
    code = generate()
    if "--check" in sys.argv:
        if OUT.read_text(encoding="utf-8") != code:
            sys.exit("web/src/dispatch.rs n'est pas à jour : python3 web/tools/gen_dispatch.py")
        return
    OUT.write_text(code, encoding="utf-8")
    print(f"{OUT.relative_to(ROOT)} : {code.count(' => {')} commandes")


if __name__ == "__main__":
    main()
