use std::sync::{Arc, Mutex};
use std::time::Duration;

use rmcp::model::{
    CallToolRequestParams, ClientConfig, ElicitRequestParams, ElicitResult, ElicitationAction,
    ErrorData, Implementation, ProtocolVersion, Tool,
};
use rmcp::service::{
    ClientLifecycleMode, RequestContext, RunningService, serve_client_with_lifecycle,
};
use rmcp::{ClientHandler, RoleClient};
use serde_json::{Value, json};
use statementproof_local_processor::{Configuration, LocalProcessor};
use statementproof_mcp_server::{ServerStopped, serve_assistant};
use tokio::io::{duplex, split};
use tokio::task::JoinHandle;
use tokio::time::timeout;

use crate::mood::Mood;
use crate::written_reading::written_reading;

const BUFFER: usize = 64 * 1024;
const LONGEST_CALL: Duration = Duration::from_secs(60);
const PATIENCE: usize = 10;
const MOST_PAGES: usize = 1_000;

type Answering = Arc<dyn Fn(usize, &Value) -> ElicitResult + Send + Sync>;

#[derive(Clone)]
pub(crate) struct Owner {
    answering: Option<Answering>,
    patience: usize,
    shown: Arc<Mutex<Vec<Value>>>,
}

pub(crate) struct Assistant {
    client: RunningService<RoleClient, Owner>,
    owner: Owner,
    server: JoinHandle<Result<(), ServerStopped>>,
}

pub(crate) fn ways_to_ask() -> [ClientLifecycleMode; 2] {
    [
        ClientLifecycleMode::Initialize,
        ClientLifecycleMode::Discover {
            preferred_versions: vec![ProtocolVersion::V_2026_07_28],
        },
    ]
}

pub(crate) fn accept(answers: Value) -> ElicitResult {
    ElicitResult::new(ElicitationAction::Accept).with_content(answers)
}

pub(crate) fn decline() -> ElicitResult {
    ElicitResult::new(ElicitationAction::Decline)
}

pub(crate) fn cancel() -> ElicitResult {
    ElicitResult::new(ElicitationAction::Cancel)
}

impl Owner {
    pub(crate) fn answering(
        answer: impl Fn(usize, &Value) -> ElicitResult + Send + Sync + 'static,
    ) -> Self {
        Self {
            patience: PATIENCE,
            ..Self::answering_everything(answer)
        }
    }

    pub(crate) fn answering_everything(
        answer: impl Fn(usize, &Value) -> ElicitResult + Send + Sync + 'static,
    ) -> Self {
        Self {
            answering: Some(Arc::new(answer)),
            patience: usize::MAX,
            shown: Arc::default(),
        }
    }

    pub(crate) fn with_broken_forms() -> Self {
        Self {
            patience: 0,
            ..Self::answering_everything(|_, _| cancel())
        }
    }

    pub(crate) fn without_forms() -> Self {
        Self {
            answering: None,
            patience: 0,
            shown: Arc::default(),
        }
    }
}

impl ClientHandler for Owner {
    fn get_info(&self) -> ClientConfig {
        let capabilities = match &self.answering {
            Some(_) => json!({ "elicitation": { "form": {} } }),
            None => json!({}),
        };
        ClientConfig::new(
            serde_json::from_value(capabilities).unwrap(),
            Implementation::new("test", "0"),
        )
    }

    async fn create_elicitation(
        &self,
        request: ElicitRequestParams,
        _: RequestContext<RoleClient>,
    ) -> Result<ElicitResult, ErrorData> {
        let mut form = serde_json::to_value(&request).unwrap();
        if let ElicitRequestParams::FormElicitationParams {
            requested_schema, ..
        } = request
        {
            form["order"] = json!(requested_schema.property_order);
        }
        let mut shown = self.shown.lock().unwrap();
        if shown.len() == self.patience {
            return Err(ErrorData::internal_error("asked too often", None));
        }
        let answer = self.answering.as_ref().unwrap()(shown.len(), &form);
        shown.push(form);
        Ok(answer)
    }
}

impl Assistant {
    pub(crate) async fn connect(configuration: &str) -> Self {
        let [initialize, _] = ways_to_ask();
        Self::connect_for(Owner::without_forms(), configuration, initialize).await
    }

    pub(crate) async fn connect_for(
        owner: Owner,
        configuration: &str,
        way: ClientLifecycleMode,
    ) -> Self {
        let configuration = Configuration::parse(configuration).unwrap();
        let settings = configuration.assistant;
        let processor = LocalProcessor::open(&configuration).unwrap();
        let (assistant_end, server_end) = duplex(BUFFER);
        let (requests, responses) = split(server_end);
        let server = tokio::spawn(serve_assistant(processor, settings, requests, responses));
        let client = serve_client_with_lifecycle(owner.clone(), assistant_end, way);
        Self {
            client: client.await.unwrap(),
            owner,
            server,
        }
    }

    pub(crate) fn forms(&self) -> Vec<Value> {
        self.owner.shown.lock().unwrap().clone()
    }

    pub(crate) async fn tools(&self) -> Vec<Tool> {
        self.client.list_all_tools().await.unwrap()
    }

    pub(crate) fn introduction(&self) -> Value {
        serde_json::to_value(self.client.peer_info().unwrap()).unwrap()
    }

    pub(crate) async fn call(&self, tool: &str, arguments: Value) -> Value {
        let request = CallToolRequestParams::new(tool.to_owned())
            .with_arguments(arguments.as_object().unwrap().clone());
        let result = timeout(LONGEST_CALL, self.client.call_tool(request)).await;
        serde_json::to_value(result.unwrap().unwrap()).unwrap()
    }

    pub(crate) async fn ask(&self, tool: &str, arguments: Value) -> Value {
        let result = self.call(tool, arguments).await;
        assert_eq!(result["isError"], false, "{result}");
        result["structuredContent"].clone()
    }

    pub(crate) async fn refusal(&self, tool: &str, arguments: Value) -> Value {
        let result = self.call(tool, arguments).await;
        assert_eq!(result["isError"], true, "{result}");
        result["structuredContent"].clone()
    }

    pub(crate) async fn read_pages(&self, mood: Mood) -> usize {
        let mut result = self.ask("read_pages", json!({})).await;
        let mut answers = 0;
        while result["pages"] != json!([]) {
            assert!(answers < MOST_PAGES, "the pages never end");
            answers += result["pages"].as_array().unwrap().len();
            let reading = written_reading(&result["pages"], |lines| mood.read(lines));
            result = self.ask("read_pages", reading).await;
        }
        answers
    }

    pub(crate) async fn export(&self, arguments: Value) -> Value {
        self.export_after(&[Mood::Careful], arguments).await
    }

    pub(crate) async fn export_after(&self, readings: &[Mood], arguments: Value) -> Value {
        for mood in readings {
            let result = self.ask("export_statements", arguments.clone()).await;
            if result["pages_to_read"] == 0 {
                return result;
            }
            self.read_pages(*mood).await;
        }
        self.ask("export_statements", arguments).await
    }

    pub(crate) async fn leave(self) -> Result<(), ServerStopped> {
        self.client.cancel().await.unwrap();
        self.server.await.unwrap()
    }
}
