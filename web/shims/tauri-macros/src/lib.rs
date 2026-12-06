//! `#[tauri::command]` pour veldra-web : la fonction reste telle quelle.
//! L'aiguillage des commandes est fait par `veldra-web` (voir `dispatch.rs`).

use proc_macro::TokenStream;

#[proc_macro_attribute]
pub fn command(_attr: TokenStream, item: TokenStream) -> TokenStream {
    item
}
