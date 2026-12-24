use super::*;
use std::{
    fs,
    time::{Duration, Instant},
};

pub fn tools() -> [Value; 2] {
    [
        json!({"name":"get_active_canvas","description":"Ask the running desktop editor which canvas is open. If editorOpen is false ask the user to open a canvas. Never guess a project.","inputSchema":{"type":"object","properties":{},"additionalProperties":false}}),
        json!({"name":"draw_on_canvas","description":"Create one editable Frame on the open canvas and ask the desktop to select it. Copy sessionId, projectId, pageId and baseRevision from get_active_canvas. Use unique operationId. Example jsx: <Frame name=\"Dashboard\" width={390} height={600} layout=\"vertical\"><Text>Olá</Text></Frame>. Use render_frame with returned frameId to inspect. saved is persistence; editorConfirmed means the app selected the frame. Never retry a saved operation with a new id.","inputSchema":{"type":"object","properties":{"sessionId":{"type":"string"},"projectId":{"type":"string"},"pageId":{"type":"string"},"baseRevision":{"type":"integer"},"operationId":{"type":"string"},"author":{"type":"string"},"jsx":{"type":"string","maxLength":128000}},"required":["sessionId","projectId","pageId","baseRevision","operationId","author","jsx"],"additionalProperties":false}}),
    ]
}

fn probe(store: &SqliteStore, request: Value) -> Result<Value, String> {
    let dir = store.directory.join("bridge");
    let id = publish(store, "probe", request)?;
    let path = dir.join(format!("answer-{id}.json"));
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(4) {
        if let Ok(bytes) = fs::read(&path) {
            let _ = fs::remove_file(path);
            return serde_json::from_slice(&bytes).map_err(|e| e.to_string());
        }
        std::thread::sleep(Duration::from_millis(45));
    }
    let _ = fs::remove_file(dir.join(format!("probe-{id}.json")));
    Err("O editor não respondeu. Abra o Imhotep com a mesma pasta de dados da ponte.".into())
}
pub fn run(store: &SqliteStore, args: &Value, draw: bool) -> Result<Value, String> {
    if !draw {
        return ok_json(&probe(store, json!({}))?);
    }
    let active = probe(store, json!({"sessionId":args["sessionId"]}))?;
    if active["editorOpen"] != true
        || ["sessionId", "projectId", "pageId"]
            .iter()
            .any(|&k| active[k] != args[k])
    {
        return Err("Canvas mudou ou está fechado. Consulte get_active_canvas.".into());
    }
    let jsx = args["jsx"].as_str().ok_or("jsx obrigatório")?;
    let mut input = args.clone();
    input["liveReceipt"] = json!(true);
    input["mode"] = json!("commit");
    input["chunks"] = json!([jsx]);
    let result = design::draw(store, &input)?;
    let receipt: Value = serde_json::from_str(
        result["content"][0]["text"]
            .as_str()
            .ok_or("Resposta inválida")?,
    )
    .map_err(|e| e.to_string())?;
    let frame = &receipt["frameId"];
    let ack=probe(store,json!({"sessionId":args["sessionId"],"projectId":args["projectId"],"pageId":args["pageId"],"frameId":frame,"revision":receipt["revision"]})).unwrap_or(Value::Null);
    ok_json(
        &json!({"saved":true,"projectId":args["projectId"],"pageId":args["pageId"],"operationId":args["operationId"],"revision":receipt["revision"],"replayed":receipt["replayed"],"frameId":frame,"editorConfirmed":ack["confirmed"]==true,"editorRevision":ack["baseRevision"]}),
    )
}
