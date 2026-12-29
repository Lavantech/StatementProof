use std::sync::Arc;

use async_trait::async_trait;
use tokio::sync::Mutex;
use tower_sessions::session::{Id, Record};
use tower_sessions::session_store::Result;
use tower_sessions::{MemoryStore, SessionStore};

#[derive(Debug, Clone, Default)]
pub(crate) struct OpenSessions(Arc<Mutex<MemoryStore>>);

#[async_trait]
impl SessionStore for OpenSessions {
    async fn create(&self, session: &mut Record) -> Result<()> {
        self.0.lock().await.create(session).await
    }

    async fn save(&self, session: &Record) -> Result<()> {
        let sessions = self.0.lock().await;
        if sessions.load(&session.id).await?.is_some() {
            sessions.save(session).await?;
        }
        Ok(())
    }

    async fn load(&self, id: &Id) -> Result<Option<Record>> {
        self.0.lock().await.load(id).await
    }

    async fn delete(&self, id: &Id) -> Result<()> {
        self.0.lock().await.delete(id).await
    }
}
