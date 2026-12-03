use std::collections::BTreeMap;
use std::io;
use std::sync::Mutex;
use std::task::{Context, Poll, Waker};

use lexique_sync::*;

#[derive(Default)]
struct MemoryStore(Mutex<BTreeMap<String, Vec<u8>>>);

impl RemoteSyncStore for MemoryStore {
    type Error = io::Error;

    async fn list(&self, prefix: &str, _cursor: Option<&str>) -> Result<RemotePage, Self::Error> {
        let objects = self
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|(path, _)| path.starts_with(prefix))
            .map(|(path, bytes)| RemoteObject {
                path: path.clone(),
                object_id: path.clone(),
                bytes: Counter(bytes.len() as u64),
            })
            .collect();
        Ok(RemotePage {
            objects,
            next_cursor: None,
        })
    }

    async fn get(&self, path: &str, max_bytes: usize) -> Result<Vec<u8>, Self::Error> {
        let objects = self.0.lock().unwrap();
        let bytes = objects
            .get(path)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "missing object"))?;
        if bytes.len() > max_bytes {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "size limit"));
        }
        Ok(bytes.clone())
    }

    async fn put_immutable(&self, path: &str, bytes: &[u8]) -> Result<PutOutcome, Self::Error> {
        let mut objects = self.0.lock().unwrap();
        if let Some(existing) = objects.get(path) {
            return if existing == bytes {
                Ok(PutOutcome::AlreadyPresent)
            } else {
                Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "immutable object differs",
                ))
            };
        }
        objects.insert(path.into(), bytes.into());
        Ok(PutOutcome::Created)
    }
}

fn ready<T>(future: impl Future<Output = T>) -> T {
    let mut future = std::pin::pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(result) => result,
        Poll::Pending => panic!("memory store must be immediately ready"),
    }
}

#[test]
fn remote_contract_supports_immutable_retry_bounded_reads_and_paged_discovery() {
    let store = MemoryStore::default();
    let path = "snapshots/a.jsonl";
    assert_eq!(
        ready(store.put_immutable(path, b"abc")).unwrap(),
        PutOutcome::Created
    );
    assert_eq!(
        ready(store.put_immutable(path, b"abc")).unwrap(),
        PutOutcome::AlreadyPresent
    );
    assert!(ready(store.put_immutable(path, b"def")).is_err());
    assert_eq!(ready(store.get(path, 3)).unwrap(), b"abc");
    assert!(ready(store.get(path, 2)).is_err());
    assert!(ready(store.get("snapshots/missing.jsonl", 3)).is_err());
    let page = ready(store.list("snapshots/", None)).unwrap();
    assert_eq!(page.objects[0].path, path);
    assert_eq!(page.objects[0].bytes, Counter(3));
    assert!(page.next_cursor.is_none());
}
