// @generated par web/tools/gen_dispatch.py : ne pas modifier à la main.
//! Aiguillage des commandes de l'appli (mêmes noms que l'appli de bureau).

#![allow(clippy::redundant_closure)]

use serde_json::Value;

use crate::rpc::{arg, blocking, plain, res, Cx, Failure, Reply};

/// Toutes les commandes connues.
#[allow(dead_code)]
pub const COMMANDS: &[&str] = &[
    "fullscreen_mode",
    "fullscreen_leave",
    "fullscreen_enter",
    "auth_state",
    "check_pseudo",
    "register",
    "login",
    "logout",
    "network_status",
    "account_info",
    "rename_pseudo",
    "change_password",
    "set_remember",
    "delete_account",
    "backup_export",
    "backup_pick",
    "backup_restore",
    "catalogue_search",
    "catalogue_remote_search",
    "vpn_status",
    "vpn_wireguard_import",
    "vpn_wireguard_remove",
    "catalogue_fiche",
    "trailer_open",
    "catalogue_torrent",
    "catalogue_image",
    "catalogue_sources",
    "catalogue_import",
    "catalogue_enrich",
    "catalogue_proposals",
    "catalogue_masked",
    "catalogue_mask",
    "catalogue_unmask",
    "shares_list",
    "shares_torrents",
    "shares_torrent_private",
    "shares_folders",
    "seedbox_get",
    "seedbox_save",
    "seedbox_forget",
    "seedbox_status",
    "seedbox_send",
    "torznab_get",
    "torznab_renew_key",
    "torznab_set_lan",
    "serveur_get",
    "serveur_save",
    "serveur_forget",
    "serveur_test",
    "serveur_trust",
    "serveur_install",
    "serveur_uninstall",
    "serveur_job",
    "serveur_state",
    "serveur_config",
    "serveur_journal",
    "serveur_action",
    "service_restart",
    "firewall_state",
    "firewall_allow",
    "torrents_list",
    "torrents_health",
    "torrent_add",
    "torrent_contents",
    "torrent_action",
    "torrent_file",
    "torrent_files",
    "torrent_detail",
    "torrent_trackers",
    "torrent_trackers_add",
    "torrent_trackers_remove",
    "torrent_trackers_check",
    "compat_status",
    "ffmpeg_status",
    "tv_list",
    "tv_search",
    "tv_send",
    "tv_control",
    "settings_get",
    "settings_put",
    "scan_status",
    "rescan_status",
    "rescan_start",
    "rescan_cancel",
    "calendar_month",
    "calendar_save",
    "calendar_delete",
    "weather",
    "update_pending",
    "update_restart",
    "maker_status",
    "maker_start",
    "pick_file",
    "maj_status",
    "maj_check",
    "maj_set_source",
    "maj_set_auto",
    "maj_install",
    "maj_set_creator",
    "maj_forget_creator",
    "maj_countersign",
    "app_restart",
    "pick_folder",
    "pick_torrent_file",
    "open_folder",
    "open_wireguard_download",
    "set_autostart",
    "interface_get",
    "interface_set",
    "api_keys",
    "api_key_set",
    "api_key_test",
    "key_helper_open",
    "messaging_heartbeat",
    "messaging_people",
    "mesh_relays",
    "chat_messages",
    "chat_send",
    "direct_messages",
    "direct_send",
    "direct_forget",
    "torrent_preview",
    "fiche_chat",
    "fiche_chat_send",
    "chat_hidden",
    "chat_hide",
    "chat_unhide",
    "creator_write",
    "creator_inbox",
    "boutique_list",
    "boutique_preview",
    "boutique_install",
    "boutique_captures",
    "boutique_auto",
    "boutique_uninstall",
    "boutique_hide",
    "boutique_hide_author",
    "boutique_publish",
    "boutique_installed",
    "notifications",
    "notifications_read",
    "notifications_remove",
    "follows_list",
    "follow_add",
    "follow_set",
    "follow_remove",
    "follows_seen",
    "follows_seasons",
    "follow_backdrop",
    "goals_get",
    "goals_set",
    "goal_set",
    "duplicates",
    "duplicates_of",
    "wishes_list",
    "wishes_search",
    "wish_add",
    "wish_withdraw",
    "plugins_list",
    "plugin_test_load",
    "plugin_test_remove",
    "save_text_file",
];

pub async fn dispatch(name: &str, args: Value, cx: &Cx) -> Reply {
    let _ = &args;
    match name {
        "fullscreen_mode" => {
            let a_on = arg(&args, "on")?;
            plain(blocking(move || crate::overrides::fullscreen_mode(a_on)).await?)
        }
        "fullscreen_leave" => {
            plain(blocking(move || crate::overrides::fullscreen_leave()).await?)
        }
        "fullscreen_enter" => {
            plain(blocking(move || crate::overrides::fullscreen_enter()).await?)
        }
        "auth_state" => {
            let a_state = cx.state();
            res(crate::commands::auth_state(a_state).await)
        }
        "check_pseudo" => {
            let a_pseudo = arg(&args, "pseudo")?;
            let a_state = cx.state();
            res(blocking(move || crate::commands::check_pseudo(a_pseudo, a_state)).await?)
        }
        "register" => {
            let a_pseudo = arg(&args, "pseudo")?;
            let a_password = arg(&args, "password")?;
            let a_accept_terms = arg(&args, "acceptTerms")?;
            let a_state = cx.state();
            res(crate::commands::register(a_pseudo, a_password, a_accept_terms, a_state).await)
        }
        "login" => {
            let a_pseudo = arg(&args, "pseudo")?;
            let a_password = arg(&args, "password")?;
            let a_remember = arg(&args, "remember")?;
            let a_state = cx.state();
            res(crate::commands::login(a_pseudo, a_password, a_remember, a_state).await)
        }
        "logout" => {
            let a_state = cx.state();
            res(crate::commands::logout(a_state).await)
        }
        "network_status" => {
            let a_state = cx.state();
            res(crate::commands::network_status(a_state).await)
        }
        "account_info" => {
            let a_state = cx.state();
            res(blocking(move || crate::account::account_info(a_state)).await?)
        }
        "rename_pseudo" => {
            let a_new_pseudo = arg(&args, "newPseudo")?;
            let a_password = arg(&args, "password")?;
            let a_state = cx.state();
            res(crate::account::rename_pseudo(a_new_pseudo, a_password, a_state).await)
        }
        "change_password" => {
            let a_current = arg(&args, "current")?;
            let a_new_password = arg(&args, "newPassword")?;
            let a_state = cx.state();
            res(crate::account::change_password(a_current, a_new_password, a_state).await)
        }
        "set_remember" => {
            let a_enabled = arg(&args, "enabled")?;
            let a_state = cx.state();
            res(crate::account::set_remember(a_enabled, a_state).await)
        }
        "delete_account" => {
            let a_password = arg(&args, "password")?;
            let a_state = cx.state();
            res(crate::account::delete_account(a_password, a_state).await)
        }
        "backup_export" => {
            let a_account_password = arg(&args, "accountPassword")?;
            let a_backup_password = arg(&args, "backupPassword")?;
            let a_display = arg(&args, "display")?;
            let a_app = cx.app();
            let a_state = cx.state();
            res(crate::backup::backup_export(a_account_password, a_backup_password, a_display, a_app, a_state).await)
        }
        "backup_pick" => {
            let a_app = cx.app();
            res(crate::backup::backup_pick(a_app).await)
        }
        "backup_restore" => {
            let a_path = arg(&args, "path")?;
            let a_password = arg(&args, "password")?;
            let a_parts = arg(&args, "parts")?;
            let a_state = cx.state();
            res(crate::backup::backup_restore(a_path, a_password, a_parts, a_state).await)
        }
        "catalogue_search" => {
            let a_query = arg(&args, "query")?;
            res(crate::proxy::catalogue_search(a_query).await)
        }
        "catalogue_remote_search" => {
            let a_query = arg(&args, "query")?;
            res(crate::proxy::catalogue_remote_search(a_query).await)
        }
        "vpn_status" => {
            res(crate::proxy::vpn_status().await)
        }
        "vpn_wireguard_import" => {
            let a_path = arg(&args, "path")?;
            res(crate::proxy::vpn_wireguard_import(a_path).await)
        }
        "vpn_wireguard_remove" => {
            let a_name = arg(&args, "name")?;
            res(crate::proxy::vpn_wireguard_remove(a_name).await)
        }
        "catalogue_fiche" => {
            let a_id = arg(&args, "id")?;
            res(crate::proxy::catalogue_fiche(a_id).await)
        }
        "trailer_open" => {
            let a_id = arg(&args, "id")?;
            let a_lang = arg(&args, "lang")?;
            res(crate::overrides::trailer_open(a_id, a_lang).await)
        }
        "catalogue_torrent" => {
            let a_hash = arg(&args, "hash")?;
            res(crate::proxy::catalogue_torrent(a_hash).await)
        }
        "catalogue_image" => {
            let a_id = arg(&args, "id")?;
            res(crate::proxy::catalogue_image(a_id).await)
        }
        "catalogue_sources" => {
            res(crate::proxy::catalogue_sources().await)
        }
        "catalogue_import" => {
            let a_source = arg(&args, "source")?;
            res(crate::proxy::catalogue_import(a_source).await)
        }
        "catalogue_enrich" => {
            let a_source = arg(&args, "source")?;
            res(crate::proxy::catalogue_enrich(a_source).await)
        }
        "catalogue_proposals" => {
            res(crate::proxy::catalogue_proposals().await)
        }
        "catalogue_masked" => {
            res(crate::proxy::catalogue_masked().await)
        }
        "catalogue_mask" => {
            let a_publisher = arg(&args, "publisher")?;
            let a_name = arg(&args, "name")?;
            res(crate::proxy::catalogue_mask(a_publisher, a_name).await)
        }
        "catalogue_unmask" => {
            let a_publisher = arg(&args, "publisher")?;
            res(crate::proxy::catalogue_unmask(a_publisher).await)
        }
        "shares_list" => {
            res(crate::proxy::shares_list().await)
        }
        "shares_torrents" => {
            let a_path = arg(&args, "path")?;
            res(crate::proxy::shares_torrents(a_path).await)
        }
        "shares_torrent_private" => {
            let a_path = arg(&args, "path")?;
            res(crate::proxy::shares_torrent_private(a_path).await)
        }
        "shares_folders" => {
            let a_path = arg(&args, "path")?;
            res(crate::proxy::shares_folders(a_path).await)
        }
        "seedbox_get" => {
            res(crate::seedbox::seedbox_get().await)
        }
        "seedbox_save" => {
            let a_kind = arg(&args, "kind")?;
            let a_url = arg(&args, "url")?;
            let a_username = arg(&args, "username")?;
            let a_password = arg(&args, "password")?;
            res(crate::seedbox::seedbox_save(a_kind, a_url, a_username, a_password).await)
        }
        "seedbox_forget" => {
            res(crate::seedbox::seedbox_forget().await)
        }
        "seedbox_status" => {
            res(crate::seedbox::seedbox_status().await)
        }
        "seedbox_send" => {
            let a_magnet = arg(&args, "magnet")?;
            res(crate::seedbox::seedbox_send(a_magnet).await)
        }
        "torznab_get" => {
            res(crate::overrides::torznab_get().await)
        }
        "torznab_renew_key" => {
            res(crate::overrides::torznab_renew_key().await)
        }
        "torznab_set_lan" => {
            let a_lan = arg(&args, "lan")?;
            res(crate::overrides::torznab_set_lan(a_lan).await)
        }
        "serveur_get" => {
            res(crate::serveur::serveur_get().await)
        }
        "serveur_save" => {
            let a_config = arg(&args, "config")?;
            res(crate::serveur::serveur_save(a_config).await)
        }
        "serveur_forget" => {
            res(crate::serveur::serveur_forget().await)
        }
        "serveur_test" => {
            res(crate::serveur::serveur_test().await)
        }
        "serveur_trust" => {
            res(crate::serveur::serveur_trust().await)
        }
        "serveur_install" => {
            res(crate::serveur::serveur_install().await)
        }
        "serveur_uninstall" => {
            let a_with_data = arg(&args, "withData")?;
            res(crate::serveur::serveur_uninstall(a_with_data).await)
        }
        "serveur_job" => {
            res(crate::serveur::serveur_job().await)
        }
        "serveur_state" => {
            res(crate::serveur::serveur_state().await)
        }
        "serveur_config" => {
            let a_config = arg(&args, "config")?;
            res(crate::serveur::serveur_config(a_config).await)
        }
        "serveur_journal" => {
            res(crate::serveur::serveur_journal().await)
        }
        "serveur_action" => {
            let a_action = arg(&args, "action")?;
            res(crate::serveur::serveur_action(a_action).await)
        }
        "service_restart" => {
            res(crate::proxy::service_restart().await)
        }
        "firewall_state" => {
            res(crate::firewall::firewall_state().await)
        }
        "firewall_allow" => {
            res(crate::firewall::firewall_allow().await)
        }
        "torrents_list" => {
            res(crate::proxy::torrents_list().await)
        }
        "torrents_health" => {
            res(crate::proxy::torrents_health().await)
        }
        "torrent_add" => {
            let a_magnet = arg(&args, "magnet")?;
            res(crate::proxy::torrent_add(a_magnet).await)
        }
        "torrent_contents" => {
            let a_magnet = arg(&args, "magnet")?;
            res(crate::proxy::torrent_contents(a_magnet).await)
        }
        "torrent_action" => {
            let a_id = arg(&args, "id")?;
            let a_action = arg(&args, "action")?;
            res(crate::proxy::torrent_action(a_id, a_action).await)
        }
        "torrent_file" => {
            let a_app = cx.app();
            let a_magnet = arg(&args, "magnet")?;
            res(crate::torrent_file::torrent_file(a_app, a_magnet).await)
        }
        "torrent_files" => {
            let a_id = arg(&args, "id")?;
            res(crate::media::torrent_files(a_id).await)
        }
        "torrent_detail" => {
            let a_id = arg(&args, "id")?;
            res(crate::media::torrent_detail(a_id).await)
        }
        "torrent_trackers" => {
            let a_id = arg(&args, "id")?;
            res(crate::trackers::torrent_trackers(a_id).await)
        }
        "torrent_trackers_add" => {
            let a_id = arg(&args, "id")?;
            let a_urls = arg(&args, "urls")?;
            res(crate::trackers::torrent_trackers_add(a_id, a_urls).await)
        }
        "torrent_trackers_remove" => {
            let a_id = arg(&args, "id")?;
            let a_url = arg(&args, "url")?;
            res(crate::trackers::torrent_trackers_remove(a_id, a_url).await)
        }
        "torrent_trackers_check" => {
            let a_id = arg(&args, "id")?;
            res(crate::trackers::torrent_trackers_check(a_id).await)
        }
        "compat_status" => {
            let a_id = arg(&args, "id")?;
            let a_index = arg(&args, "index")?;
            let a_lang = arg(&args, "lang")?;
            let a_start = arg(&args, "start")?;
            res(crate::media::compat_status(a_id, a_index, a_lang, a_start).await)
        }
        "ffmpeg_status" => {
            let a_install = arg(&args, "install")?;
            res(crate::media::ffmpeg_status(a_install).await)
        }
        "tv_list" => {
            res(crate::tv::tv_list().await)
        }
        "tv_search" => {
            res(crate::tv::tv_search().await)
        }
        "tv_send" => {
            let a_tv = arg(&args, "tv")?;
            let a_torrent = arg(&args, "torrent")?;
            let a_index = arg(&args, "index")?;
            let a_compat = arg(&args, "compat")?;
            res(crate::tv::tv_send(a_tv, a_torrent, a_index, a_compat).await)
        }
        "tv_control" => {
            let a_tv = arg(&args, "tv")?;
            let a_action = arg(&args, "action")?;
            res(crate::tv::tv_control(a_tv, a_action).await)
        }
        "settings_get" => {
            res(crate::proxy::settings_get().await)
        }
        "settings_put" => {
            let a_settings = arg(&args, "settings")?;
            res(crate::proxy::settings_put(a_settings).await)
        }
        "scan_status" => {
            res(crate::proxy::scan_status().await)
        }
        "rescan_status" => {
            res(crate::proxy::rescan_status().await)
        }
        "rescan_start" => {
            res(crate::proxy::rescan_start().await)
        }
        "rescan_cancel" => {
            res(crate::proxy::rescan_cancel().await)
        }
        "calendar_month" => {
            let a_month = arg(&args, "month")?;
            let a_sources = arg(&args, "sources")?;
            let a_country = arg(&args, "country")?;
            let a_language = arg(&args, "language")?;
            res(crate::proxy::calendar_month(a_month, a_sources, a_country, a_language).await)
        }
        "calendar_save" => {
            let a_event = arg(&args, "event")?;
            res(crate::proxy::calendar_save(a_event).await)
        }
        "calendar_delete" => {
            let a_id = arg(&args, "id")?;
            res(crate::proxy::calendar_delete(a_id).await)
        }
        "weather" => {
            let a_city = arg(&args, "city")?;
            let a_language = arg(&args, "language")?;
            res(crate::weather::weather(a_city, a_language).await)
        }
        "update_pending" => {
            res(crate::update_prompt::update_pending().await)
        }
        "update_restart" => {
            res(blocking(move || crate::overrides::update_restart()).await?)
        }
        "maker_status" => {
            res(crate::proxy::maker_status().await)
        }
        "maker_start" => {
            let a_path = arg(&args, "path")?;
            let a_trackers = arg(&args, "trackers")?;
            res(crate::proxy::maker_start(a_path, a_trackers).await)
        }
        "pick_file" => {
            let a_app = cx.app();
            res(crate::system::pick_file(a_app).await)
        }
        "maj_status" => {
            res(crate::proxy::maj_status().await)
        }
        "maj_check" => {
            res(crate::proxy::maj_check().await)
        }
        "maj_set_source" => {
            let a_source = arg(&args, "source")?;
            res(crate::proxy::maj_set_source(a_source).await)
        }
        "maj_set_auto" => {
            let a_auto = arg(&args, "auto")?;
            res(crate::proxy::maj_set_auto(a_auto).await)
        }
        "maj_install" => {
            res(crate::proxy::maj_install().await)
        }
        "maj_set_creator" => {
            let a_key = arg(&args, "key")?;
            res(crate::proxy::maj_set_creator(a_key).await)
        }
        "maj_forget_creator" => {
            res(crate::proxy::maj_forget_creator().await)
        }
        "maj_countersign" => {
            res(crate::proxy::maj_countersign().await)
        }
        "app_restart" => {
            plain(blocking(move || crate::overrides::app_restart()).await?)
        }
        "pick_folder" => {
            let a_app = cx.app();
            res(crate::system::pick_folder(a_app).await)
        }
        "pick_torrent_file" => {
            let a_app = cx.app();
            res(crate::system::pick_torrent_file(a_app).await)
        }
        "open_folder" => {
            let a_path = arg(&args, "path")?;
            res(blocking(move || crate::overrides::open_folder(a_path)).await?)
        }
        "open_wireguard_download" => {
            res(blocking(move || crate::overrides::open_wireguard_download()).await?)
        }
        "set_autostart" => {
            let a_enabled = arg(&args, "enabled")?;
            res(crate::overrides::set_autostart(a_enabled).await)
        }
        "interface_get" => {
            plain(blocking(move || crate::system::interface_get()).await?)
        }
        "interface_set" => {
            let a_prefs = arg(&args, "prefs")?;
            res(blocking(move || crate::system::interface_set(a_prefs)).await?)
        }
        "api_keys" => {
            let a_state = cx.state();
            res(crate::system::api_keys(a_state).await)
        }
        "api_key_set" => {
            let a_id = arg(&args, "id")?;
            let a_value = arg(&args, "value")?;
            let a_state = cx.state();
            res(crate::system::api_key_set(a_id, a_value, a_state).await)
        }
        "api_key_test" => {
            let a_id = arg(&args, "id")?;
            let a_state = cx.state();
            res(crate::system::api_key_test(a_id, a_state).await)
        }
        "key_helper_open" => {
            let a_provider = arg(&args, "provider")?;
            let a_texts = arg(&args, "texts")?;
            res(crate::overrides::key_helper_open(a_provider, a_texts).await)
        }
        "messaging_heartbeat" => {
            let a_online = arg(&args, "online")?;
            let a_state = cx.state();
            res(crate::messaging::messaging_heartbeat(a_online, a_state).await)
        }
        "messaging_people" => {
            res(crate::messaging::messaging_people().await)
        }
        "mesh_relays" => {
            res(crate::messaging::mesh_relays().await)
        }
        "chat_messages" => {
            res(crate::messaging::chat_messages().await)
        }
        "chat_send" => {
            let a_text = arg(&args, "text")?;
            let a_reply_to = arg(&args, "replyTo")?;
            let a_attachment = arg(&args, "attachment")?;
            let a_state = cx.state();
            res(crate::messaging::chat_send(a_text, a_reply_to, a_attachment, a_state).await)
        }
        "direct_messages" => {
            let a_after = arg(&args, "after")?;
            let a_state = cx.state();
            res(crate::messaging::direct_messages(a_after, a_state).await)
        }
        "direct_send" => {
            let a_to = arg(&args, "to")?;
            let a_text = arg(&args, "text")?;
            let a_reply_to = arg(&args, "replyTo")?;
            let a_attachment = arg(&args, "attachment")?;
            let a_state = cx.state();
            res(crate::messaging::direct_send(a_to, a_text, a_reply_to, a_attachment, a_state).await)
        }
        "direct_forget" => {
            let a_rows = arg(&args, "rows")?;
            let a_state = cx.state();
            res(crate::messaging::direct_forget(a_rows, a_state).await)
        }
        "torrent_preview" => {
            let a_data = arg(&args, "data")?;
            res(crate::messaging::torrent_preview(a_data).await)
        }
        "fiche_chat" => {
            let a_id = arg(&args, "id")?;
            let a_state = cx.state();
            res(crate::messaging::fiche_chat(a_id, a_state).await)
        }
        "fiche_chat_send" => {
            let a_id = arg(&args, "id")?;
            let a_text = arg(&args, "text")?;
            let a_reply_to = arg(&args, "replyTo")?;
            let a_state = cx.state();
            res(crate::messaging::fiche_chat_send(a_id, a_text, a_reply_to, a_state).await)
        }
        "chat_hidden" => {
            res(crate::messaging::chat_hidden().await)
        }
        "chat_hide" => {
            let a_user = arg(&args, "user")?;
            let a_pseudo = arg(&args, "pseudo")?;
            res(crate::messaging::chat_hide(a_user, a_pseudo).await)
        }
        "chat_unhide" => {
            let a_user = arg(&args, "user")?;
            res(crate::messaging::chat_unhide(a_user).await)
        }
        "creator_write" => {
            let a_text = arg(&args, "text")?;
            let a_images = arg(&args, "images")?;
            res(crate::creator::creator_write(a_text, a_images).await)
        }
        "creator_inbox" => {
            res(crate::creator::creator_inbox().await)
        }
        "boutique_list" => {
            let a_form = arg(&args, "form")?;
            let a_q = arg(&args, "q")?;
            res(crate::boutique::boutique_list(a_form, a_q).await)
        }
        "boutique_preview" => {
            let a_id = arg(&args, "id")?;
            res(crate::boutique::boutique_preview(a_id).await)
        }
        "boutique_install" => {
            let a_id = arg(&args, "id")?;
            res(crate::boutique::boutique_install(a_id).await)
        }
        "boutique_captures" => {
            let a_id = arg(&args, "id")?;
            res(crate::boutique::boutique_captures(a_id).await)
        }
        "boutique_auto" => {
            let a_id = arg(&args, "id")?;
            let a_auto = arg(&args, "auto")?;
            res(crate::boutique::boutique_auto(a_id, a_auto).await)
        }
        "boutique_uninstall" => {
            let a_id = arg(&args, "id")?;
            res(crate::boutique::boutique_uninstall(a_id).await)
        }
        "boutique_hide" => {
            let a_id = arg(&args, "id")?;
            let a_hidden = arg(&args, "hidden")?;
            res(crate::boutique::boutique_hide(a_id, a_hidden).await)
        }
        "boutique_hide_author" => {
            let a_key = arg(&args, "key")?;
            let a_hidden = arg(&args, "hidden")?;
            res(crate::boutique::boutique_hide_author(a_key, a_hidden).await)
        }
        "boutique_publish" => {
            let a_payload = arg(&args, "payload")?;
            res(crate::boutique::boutique_publish(a_payload).await)
        }
        "boutique_installed" => {
            res(crate::boutique::boutique_installed().await)
        }
        "notifications" => {
            res(crate::home::notifications().await)
        }
        "notifications_read" => {
            res(crate::home::notifications_read().await)
        }
        "notifications_remove" => {
            let a_id = arg(&args, "id")?;
            res(crate::home::notifications_remove(a_id).await)
        }
        "follows_list" => {
            res(crate::home::follows_list().await)
        }
        "follow_add" => {
            let a_work = arg(&args, "work")?;
            let a_title = arg(&args, "title")?;
            res(crate::home::follow_add(a_work, a_title).await)
        }
        "follow_set" => {
            let a_work = arg(&args, "work")?;
            let a_quality = arg(&args, "quality")?;
            let a_auto = arg(&args, "auto")?;
            res(crate::home::follow_set(a_work, a_quality, a_auto).await)
        }
        "follow_remove" => {
            let a_work = arg(&args, "work")?;
            res(crate::home::follow_remove(a_work).await)
        }
        "follows_seen" => {
            res(crate::home::follows_seen().await)
        }
        "follows_seasons" => {
            res(crate::home::follows_seasons().await)
        }
        "follow_backdrop" => {
            let a_work = arg(&args, "work")?;
            res(crate::home::follow_backdrop(a_work).await)
        }
        "goals_get" => {
            res(crate::home::goals_get().await)
        }
        "goals_set" => {
            let a_rules = arg(&args, "rules")?;
            res(crate::home::goals_set(a_rules).await)
        }
        "goal_set" => {
            let a_id = arg(&args, "id")?;
            let a_target = arg(&args, "target")?;
            res(crate::home::goal_set(a_id, a_target).await)
        }
        "duplicates" => {
            res(crate::home::duplicates().await)
        }
        "duplicates_of" => {
            let a_id = arg(&args, "id")?;
            res(crate::home::duplicates_of(a_id).await)
        }
        "wishes_list" => {
            res(crate::home::wishes_list().await)
        }
        "wishes_search" => {
            let a_query = arg(&args, "query")?;
            res(crate::home::wishes_search(a_query).await)
        }
        "wish_add" => {
            let a_kind = arg(&args, "kind")?;
            let a_tmdb = arg(&args, "tmdb")?;
            let a_pseudo = arg(&args, "pseudo")?;
            res(crate::home::wish_add(a_kind, a_tmdb, a_pseudo).await)
        }
        "wish_withdraw" => {
            let a_work = arg(&args, "work")?;
            res(crate::home::wish_withdraw(a_work).await)
        }
        "plugins_list" => {
            res(crate::plugins::plugins_list().await)
        }
        "plugin_test_load" => {
            let a_package_b64 = arg(&args, "packageB64")?;
            res(crate::plugins::plugin_test_load(a_package_b64).await)
        }
        "plugin_test_remove" => {
            res(crate::plugins::plugin_test_remove().await)
        }
        "save_text_file" => {
            let a_app = cx.app();
            let a_name = arg(&args, "name")?;
            let a_text = arg(&args, "text")?;
            res(crate::plugins::save_text_file(a_app, a_name, a_text).await)
        }
        _ => Err(Failure::Unknown),
    }
}
