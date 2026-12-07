use crate::commands::State;
use sealscreen_cloud::{provision, server, update};
use serde::Serialize;
use tauri::ipc::Channel;

type Out<T> = Result<T, String>;

fn bundle() -> provision::Bundle<'static> {
    provision::Bundle { build: env!("TELINHA_WORKER_BUILD"), script: include_str!(concat!(env!("OUT_DIR"), "/worker.js")), migrations: include!(concat!(env!("OUT_DIR"), "/migrations.rs")) }
}

async fn blocking<T: Send + 'static>(job: impl FnOnce() -> anyhow::Result<T> + Send + 'static) -> Out<T> {
    tauri::async_runtime::spawn_blocking(move || job().map_err(|e| format!("{e:#}"))).await.map_err(|e| e.to_string())?
}

fn install(options: &provision::Options, on_step: &Channel<provision::Step>) -> anyhow::Result<provision::Deployed> {
    let deployed = provision::deploy(&bundle(), options, |step| {
        let _ = on_step.send(step);
    })?;
    server::select(&deployed.server)?;
    sealscreen_cloud::save_deploy_token(&deployed.server, &options.token)?;
    Ok(deployed)
}

#[tauri::command]
pub async fn community_inspect(token: String) -> Out<provision::Account> {
    blocking(move || provision::inspect(&token)).await
}

#[tauri::command]
pub async fn community_deploy(state: tauri::State<'_, State>, options: provision::Options, on_step: Channel<provision::Step>) -> Out<provision::Deployed> {
    let deployed = blocking(move || install(&options, &on_step)).await?;
    state.reset();
    Ok(deployed)
}

#[derive(Serialize)]
pub struct Admin {
    outdated: bool,
    features: server::Features,
}

#[tauri::command]
pub async fn community_admin() -> Out<Option<Admin>> {
    blocking(|| {
        let Some(server) = server::current() else { return Ok(None) };
        if sealscreen_cloud::deploy_token(&server).is_none() {
            return Ok(None);
        }
        let meta = server::check(&server)?;
        let outdated = meta.build != env!("TELINHA_WORKER_BUILD") && update::is_newer(env!("TELINHA_VERSION"), &meta.version);
        Ok(Some(Admin { outdated, features: meta.features }))
    })
    .await
}

#[tauri::command]
pub async fn community_update(storage: bool, klipy_key: Option<String>, on_step: Channel<provision::Step>) -> Out<provision::Deployed> {
    blocking(move || {
        let server = server::current().ok_or_else(|| anyhow::anyhow!("nenhuma comunidade escolhida"))?;
        let token = sealscreen_cloud::deploy_token(&server).ok_or_else(|| anyhow::anyhow!("Este aparelho não guarda o token da Cloudflare desta comunidade."))?;
        install(&provision::Options { token, subdomain: None, storage, klipy_key }, &on_step)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn deploys_to_cloudflare() {
        let Ok(file) = std::env::var("TELINHA_TEST_CF_TOKEN_FILE") else { return };
        assert!(std::env::var_os("TELINHA_TEST_SESSION").is_some());
        let token = std::fs::read_to_string(file).unwrap().trim().to_string();
        sealscreen_cloud::set_data_dir(std::env::temp_dir().join(format!("telinha-provision-test-{}", std::process::id())));
        let account = provision::inspect(&token).unwrap();
        println!("subdomain {:?}, deployed {}, storage {}, storage enabled {}", account.subdomain, account.deployed, account.storage, account.storage_enabled);
        let storage = std::env::var_os("TELINHA_TEST_STORAGE").is_some();
        let options = provision::Options { token, subdomain: std::env::var("TELINHA_TEST_SUBDOMAIN").ok(), storage, klipy_key: None };
        let first = provision::deploy(&bundle(), &options, |step| println!("{step:?}")).unwrap();
        println!("server {}, claimed {}, features {:?}", first.server, first.claimed, first.features);
        assert_eq!(first.features.images, storage);
        assert!(first.features.streams);
        server::select(&first.server).unwrap();
        let mut api = sealscreen_cloud::Api::load();
        let password = std::env::var("TELINHA_TEST_PASSWORD").unwrap();
        if first.claimed {
            api.login("dono_teste", &password).unwrap();
        } else {
            api.bootstrap(&first.bootstrap_token, "dono_teste", "Dono", &password).unwrap();
        }
        let group = api.create_group("Grupo de teste").unwrap();
        api.realtime_session(&group.id).unwrap();
        println!("usage {:?}", api.usage().unwrap());
        if storage {
            let picture: Vec<u8> = vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1f, 0x15, 0xc4, 0x89, 0, 0, 0, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0, 1, 0, 0, 5, 0, 1, 0x0d, 0x0a, 0x2d, 0xb4, 0, 0, 0, 0, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82];
            let upload = sealscreen_cloud::ImageUpload { image: picture.clone(), preview: picture.clone(), width: 1, height: 1 };
            let sent = api.send_image_message(&group.id, "", "teste-imagem", None, &upload).unwrap();
            assert_eq!(api.chat_image(&group.id, &sent.image.unwrap().id, false, 1_000_000).unwrap(), picture);
            println!("image stored and read back");
        }
        let second = provision::deploy(&bundle(), &options, |_| {}).unwrap();
        assert!(second.claimed);
        assert!(second.features.streams);
        api.realtime_session(&group.id).unwrap();
        api.delete_group(&group.id).unwrap();
    }
}
