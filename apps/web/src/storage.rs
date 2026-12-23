use super::*;
use rexie::{ObjectStore, Rexie, TransactionMode};
use wasm_bindgen::{JsCast, JsValue};
const KEY: &str = "solo-texas-holdem-save";
const STORE: &str = "saves";
fn unavailable<T>(_: T) -> String {
    "Browser storage unavailable".into()
}
async fn database() -> StorageResult<Rexie> {
    Rexie::builder("solo-texas-holdem")
        .version(1)
        .add_object_store(ObjectStore::new(STORE))
        .build()
        .await
        .map_err(unavailable)
}
async fn read(db: &Rexie) -> StorageResult<Option<String>> {
    let tx = db
        .transaction(&[STORE], TransactionMode::ReadOnly)
        .map_err(unavailable)?;
    let value = tx
        .store(STORE)
        .map_err(unavailable)?
        .get(KEY.into())
        .await
        .map_err(unavailable)?;
    value
        .map(|v| {
            js_sys::JSON::stringify(&v)
                .map(String::from)
                .map_err(unavailable)
        })
        .transpose()
}
async fn persist(db: &Rexie, data: &SaveDataV1, migrate: bool) -> StorageResult<()> {
    let object = js_sys::JSON::parse(&data.encode().map_err(unavailable)?).map_err(unavailable)?;
    let tx = db
        .transaction(&[STORE], TransactionMode::ReadWrite)
        .map_err(unavailable)?;
    let store = tx.store(STORE).map_err(unavailable)?;
    let key = JsValue::from_str(KEY);
    // Never overwrite a concurrent first save while migrating.
    if migrate {
        store.add(&object, Some(&key)).await
    } else {
        store.put(&object, Some(&key)).await
    }
    .map_err(unavailable)?;
    if !tx.done().await.map_err(unavailable)?.is_committed() {
        return Err(unavailable(()));
    }
    Ok(())
}
fn decode(text: &str) -> StorageResult<SaveDataV1> {
    SaveDataV1::decode(text).map_err(|_| "Invalid save".into())
}
async fn load(db: &Rexie) -> StorageResult<SaveDataV1> {
    if let Some(text) = read(db).await? {
        return decode(&text);
    }
    let local = web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .ok_or_else(|| unavailable(()))?;
    let Some(text) = local.get_item(KEY).map_err(unavailable)? else {
        return Ok(Default::default());
    };
    let data = decode(&text)?;
    persist(db, &data, true).await?;
    let saved = decode(&read(db).await?.ok_or_else(|| unavailable(()))?)?;
    if saved.encode().map_err(unavailable)? == data.encode().map_err(unavailable)?
        && local.get_item(KEY).ok().flatten().as_ref() == Some(&text)
    {
        let _ = local.remove_item(KEY);
    }
    Ok(saved)
}
pub fn download(text: String, name: &str) -> std::result::Result<(), JsValue> {
    use web_sys::{Blob, HtmlAnchorElement, Url};
    let doc = web_sys::window()
        .and_then(|w| w.document())
        .ok_or(JsValue::NULL)?;
    let a = doc.create_element("a")?.dyn_into::<HtmlAnchorElement>()?;
    let parts = js_sys::Array::of1(&text.into());
    let url = Url::create_object_url_with_blob(&Blob::new_with_str_sequence(&parts)?)?;
    a.set_href(&url);
    a.set_download(name);
    a.click();
    wasm_bindgen_futures::spawn_local(async move {
        gloo_timers::future::TimeoutFuture::new(1000).await;
        let _ = Url::revoke_object_url(&url);
    });
    Ok(())
}
impl SaveStore for Web {
    fn load(&self) -> session::Task<StorageResult<SaveDataV1>> {
        Box::pin(async {
            let db = database().await?;
            let result = load(&db).await;
            db.close();
            result
        })
    }
    fn write(&self, data: SaveDataV1) -> session::Task<StorageResult<()>> {
        Box::pin(async move {
            let db = database().await?;
            let result = persist(&db, &data, false).await;
            db.close();
            result
        })
    }
    fn export(&self, json: String) -> StorageResult<()> {
        download(json, "texas-holdem.json").map_err(unavailable)
    }
}
