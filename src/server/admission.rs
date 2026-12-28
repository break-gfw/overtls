use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{Arc, Mutex},
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

pub(super) struct Admission {
    slots: Arc<Semaphore>,
    sources: Mutex<HashMap<IpAddr, usize>>,
    per_source: usize,
}

pub(super) struct Session {
    admission: Arc<Admission>,
    source: IpAddr,
    _slot: OwnedSemaphorePermit,
}

impl Admission {
    pub(super) fn new(total: usize, per_source: usize) -> Arc<Self> {
        Arc::new(Self {
            slots: Arc::new(Semaphore::new(total)),
            sources: Mutex::new(HashMap::new()),
            per_source,
        })
    }

    pub(super) fn admit(self: &Arc<Self>, source: IpAddr) -> Option<Session> {
        let slot = self.slots.clone().try_acquire_owned().ok()?;
        let source = source.to_canonical();
        let mut sources = self.sources.lock().unwrap();
        let count = sources.entry(source).or_default();
        if *count >= self.per_source {
            return None;
        }
        *count += 1;
        Some(Session {
            admission: self.clone(),
            source,
            _slot: slot,
        })
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let mut sources = self.admission.sources.lock().unwrap();
        let count = sources.get_mut(&self.source).unwrap();
        *count -= 1;
        if *count == 0 {
            sources.remove(&self.source);
        }
    }
}

#[test]
fn enforces_both_limits_and_releases_slots() {
    let limits = Admission::new(2, 1);
    let first = limits.admit("127.0.0.1".parse().unwrap()).unwrap();
    assert!(limits.admit("::ffff:127.0.0.1".parse().unwrap()).is_none());
    let second = limits.admit("::1".parse().unwrap()).unwrap();
    assert!(limits.admit("192.0.2.1".parse().unwrap()).is_none());
    drop(first);
    assert!(limits.admit("127.0.0.1".parse().unwrap()).is_some());
    drop(second);
    assert!(limits.sources.lock().unwrap().is_empty());
}

#[tokio::test]
async fn first_request_deadline_releases_silent_peer() {
    use tokio::io::AsyncReadExt;
    let (mut client, server) = tokio::io::duplex(256);
    let result = super::handle_incoming(
        server,
        "127.0.0.1:5000".parse().unwrap(),
        super::Config::default(),
        Arc::new(super::Mutex::new(super::TrafficAudit::new())),
    )
    .await;
    assert!(matches!(result, Err(super::Error::Io(err)) if err.kind() == std::io::ErrorKind::TimedOut));
    assert_eq!(client.read(&mut [0]).await.unwrap(), 0);
}
