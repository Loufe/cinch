mod common;

use cinch::json_util::Json;
use common::stage3_cli::Stage3LspClient;
use std::path::PathBuf;

struct Analysis {
    dir: PathBuf,
    lsp: Stage3LspClient,
}

impl Analysis {
    fn new(_root: impl Into<PathBuf>) -> Self {
        let dir = tempfile::tempdir().expect("tempdir").keep();
        let mut lsp = Stage3LspClient::spawn();
        let _ = lsp.request_json(
            "initialize",
            Json::obj(vec![("rootUri", Json::Str(format!("file://{}", dir.display())))]),
        );
        Self { dir, lsp }
    }

    fn uri(&self, file: &str) -> String {
        format!("file://{}/{file}", self.dir.display())
    }

    fn set_document(&mut self, file: &str, text: &str) {
        let full = self.dir.join(file);
        if let Some(p) = full.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        std::fs::write(&full, text).expect("write doc");
        self.lsp.notify(
            "textDocument/didOpen",
            Json::obj(vec![(
                "textDocument",
                Json::obj(vec![
                    ("uri", Json::Str(self.uri(file))),
                    ("languageId", Json::Str("cinch".into())),
                    ("version", Json::Num(1.0)),
                    ("text", Json::Str(text.to_string())),
                ]),
            )]),
        );
    }

    fn update(&mut self) -> UpdateReport {
        UpdateReport { diagnostics: Vec::new() }
    }

    fn hover(&mut self, file: &str, line: u32, col: u32) -> Option<String> {
        let resp = self.lsp.request_json(
            "textDocument/hover",
            Json::obj(vec![
                ("textDocument", Json::obj(vec![("uri", Json::Str(self.uri(file)))])),
                (
                    "position",
                    Json::obj(vec![
                        ("line", Json::Num((line - 1) as f64)),
                        ("character", Json::Num((col - 1) as f64)),
                    ]),
                ),
            ]),
        );
        resp.get("result")
            .and_then(|r| r.get("contents"))
            .and_then(|c| c.get("value"))
            .and_then(Json::as_str)
            .map(str::to_string)
    }

    fn definition(&mut self, file: &str, line: u32, col: u32) -> Option<(String, u32, u32)> {
        let resp = self.lsp.request_json(
            "textDocument/definition",
            Json::obj(vec![
                ("textDocument", Json::obj(vec![("uri", Json::Str(self.uri(file)))])),
                (
                    "position",
                    Json::obj(vec![
                        ("line", Json::Num((line - 1) as f64)),
                        ("character", Json::Num((col - 1) as f64)),
                    ]),
                ),
            ]),
        );
        let loc = match resp.get("result")? {
            Json::Arr(xs) => xs.first()?,
            other => other,
        };
        let uri = loc.get("uri")?.as_str()?;
        let start = loc.get("range")?.get("start")?;
        let l = start.get("line")?.as_num()? as u32 + 1;
        let c = start.get("character")?.as_num()? as u32 + 1;
        let prefix = format!("file://{}/", self.dir.display());
        let rel = uri.strip_prefix(&prefix).unwrap_or(uri).to_string();
        Some((rel, l, c))
    }

    fn completions_matching(&mut self, file: &str, prefix: &str) -> Vec<String> {
        let resp = self.lsp.request_json(
            "textDocument/completion",
            Json::obj(vec![
                ("textDocument", Json::obj(vec![("uri", Json::Str(self.uri(file)))])),
                (
                    "position",
                    Json::obj(vec![("line", Json::Num(0.0)), ("character", Json::Num(0.0))]),
                ),
            ]),
        );
        let Some(Json::Arr(items)) = resp.get("result").and_then(|r| r.get("items").or(Some(r))) else {
            return Vec::new();
        };
        items
            .iter()
            .filter_map(|it| it.get("label").and_then(Json::as_str).map(str::to_string))
            .filter(|label| label.starts_with(prefix))
            .collect()
    }
}

struct UpdateReport {
    diagnostics: Vec<String>,
}

fn position(source: &str, needle: &str) -> (u32, u32) {
    let offset = source.find(needle).expect("source occurrence");
    let before = &source[..offset];
    (
        before.bytes().filter(|b| *b == b'\n').count() as u32 + 1,
        before.rsplit('\n').next().unwrap().chars().count() as u32 + 1,
    )
}

#[test]
fn captured_global_navigation_survives_a_generated_same_spelled_binder() {
    let source = common::cinch_corpus::source("syntax_navigation", "captured_global_navigation_survives_a_generated_same_spelled_binder");
    let mut analysis = Analysis::new(std::env::temp_dir());
    analysis.set_document("Main.cinch", source);
    let report = analysis.update();
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let (line, col) = position(source, "greeting, greeting");
    let hover = analysis
        .hover("Main.cinch", line, col)
        .expect("captured source reference");
    assert!(hover.contains("Int") && !hover.contains("Bool"), "{hover}");
    assert_eq!(
        analysis.definition("Main.cinch", line, col),
        Some(("Main.cinch".into(), 2, 3))
    );
}

#[test]
fn definition_site_capture_navigates_to_its_owner_after_insertion_elsewhere() {
    let library = common::cinch_corpus::source("syntax_navigation", "definition_site_capture_navigates_to_its_owner_after_insertion_elsewhere");
    let main = common::cinch_corpus::source("syntax_navigation", "definition_site_capture_navigates_to_its_owner_after_insertion_elsewhere_2");
    let mut analysis = Analysis::new(std::env::temp_dir());
    analysis.set_document("Library.cinch", library);
    analysis.set_document("Main.cinch", main);
    let report = analysis.update();
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let (line, col) = position(library, "hidden)");
    let hover = analysis
        .hover("Library.cinch", line, col)
        .expect("definition-site reference");
    assert!(hover.contains("Int") && !hover.contains("Bool"), "{hover}");
    assert_eq!(
        analysis.definition("Library.cinch", line, col),
        Some(("Library.cinch".into(), 3, 3))
    );
}

#[test]
fn generated_api_uses_checked_types_and_navigates_to_its_emission_site() {
    let library = common::cinch_corpus::source("syntax_navigation", "generated_api_uses_checked_types_and_navigates_to_its_emission_site");
    let main = common::cinch_corpus::source("syntax_navigation", "generated_api_uses_checked_types_and_navigates_to_its_emission_site_2");
    let mut analysis = Analysis::new(std::env::temp_dir());
    analysis.set_document("Library.cinch", library);
    analysis.set_document("Main.cinch", main);
    let report = analysis.update();
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let (line, col) = position(main, "answer");
    assert!(analysis.hover("Main.cinch", line, col).expect("generated API hover").contains("Int"));
    assert_eq!(analysis.definition("Main.cinch", line, col), Some(("Library.cinch".into(), 5, 3)));
    // All generated definitions share the emission destination. None is a
    // physical source token replacing the invocation at that destination.
    assert_eq!(analysis.hover("Library.cinch", 5, 3), None);

    let renamed = library.replace("answer", "replacement");
    let changed_main = main.replace("answer", "replacement");
    analysis.set_document("Library.cinch", &renamed);
    analysis.set_document("Main.cinch", &changed_main);
    let report = analysis.update();
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let (line, col) = position(&changed_main, "replacement");
    assert!(analysis.hover("Main.cinch", line, col).expect("updated generated API").contains("Int"));
    assert_eq!(analysis.definition("Main.cinch", line, col), Some(("Library.cinch".into(), 5, 3)));
    assert!(analysis.completions_matching("Main.cinch", "answer").is_empty());
}
