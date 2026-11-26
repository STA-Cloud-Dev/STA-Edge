use crate::{
    caddy_parser::{self, DomainInput, Site},
    database::AppState,
    models::*,
    remote::Remote,
    security::shell_quote,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};

pub fn digest(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
pub fn encode(text: &str) -> String {
    STANDARD.encode(text)
}
pub fn root(path: &str) -> Result<String> {
    let parent = path.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
    if parent.is_empty() || parent == "/" {
        return Err(AppError::new(
            "Place the Caddyfile in a dedicated directory before using configuration management.",
        ));
    }
    Ok(parent.into())
}
pub fn absolute(base: &str, value: &str) -> Result<String> {
    if value.chars().any(|c| c.is_control()) || value.contains('"') || value.contains('\\') {
        return Err(AppError::new("Unsupported import path characters."));
    }
    let joined = if value.starts_with('/') {
        value.to_string()
    } else {
        format!("{base}/{value}")
    };
    let mut parts = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Err(AppError::new("Invalid import traversal."));
                }
            }
            _ => parts.push(part),
        }
    }
    Ok(format!("/{}", parts.join("/")))
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub path: String,
    pub content: String,
    pub checksum: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigGraph {
    pub main: String,
    pub root: String,
    pub inventory: String,
    pub documents: Vec<Document>,
    pub sites: Vec<Site>,
    pub checksum: String,
}
impl ConfigGraph {
    pub fn hash(&self) -> String {
        digest(
            &self
                .documents
                .iter()
                .map(|d| format!("{}:{}", d.path, d.checksum))
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }
}
pub fn inventory_script(root: &str) -> String {
    format!("find -L {} -maxdepth 12 -type f ! -name '*.sta-pending-*' ! -name '*.sta-restore-*' -print | LC_ALL=C sort",shell_quote(root))
}

pub async fn load(remote: &Remote, node: &Node) -> Result<ConfigGraph> {
    let root = root(&node.caddyfile)?;
    let listing = remote
        .checked(&format!("set -eu\n{}\n", inventory_script(&root)))
        .await?;
    let candidates = listing.lines().map(str::to_string).collect::<Vec<_>>();
    if candidates.len() > 4000 {
        return Err(AppError::new(
            "Configuration directory has too many files (limit 4000).",
        ));
    }
    let mut documents = BTreeMap::new();
    let mut queue = vec![node.caddyfile.clone()];
    let mut unresolved = Vec::new();
    let mut snippet_names = HashSet::new();
    while let Some(path) = queue.pop() {
        if documents.contains_key(&path) {
            continue;
        }
        if documents.len() >= 128 {
            return Err(AppError::new("Import graph exceeds 128 files."));
        }
        let content = remote.read(&path).await?;
        if documents
            .values()
            .map(|d: &Document| d.content.len())
            .sum::<usize>()
            + content.len()
            > 8 * 1024 * 1024
        {
            return Err(AppError::new("Configuration graph exceeds 8 MiB."));
        }
        let tokens = caddy_parser::lex(&content)?;
        snippet_names.extend(
            tokens
                .iter()
                .filter(|t| t.depth == 0 && t.text.starts_with('(') && t.text.ends_with(')'))
                .map(|t| t.text[1..t.text.len() - 1].to_owned()),
        );
        for (_, import) in caddy_parser::imports(&content)? {
            if snippet_names.contains(&import) {
                continue;
            }
            if import.contains('{') {
                return Err(AppError::new("Environment/dynamic import paths require manual review; no configuration will be written."));
            }
            let base = path.rsplit_once('/').unwrap().0;
            let pattern = absolute(base, &import)?;
            if !pattern.starts_with(&format!("{root}/")) {
                return Err(AppError::new("Imports outside the Caddyfile directory tree cannot be staged safely. Keep these files unchanged or relocate them explicitly."));
            }
            let matcher = globset::GlobBuilder::new(&pattern)
                .literal_separator(true)
                .build()
                .map_err(|_| AppError::new("Invalid Caddy import glob."))?
                .compile_matcher();
            let matches = candidates
                .iter()
                .filter(|p| {
                    matcher.is_match(p.as_str())
                        && (!import.contains('*')
                            || !p.rsplit('/').next().unwrap_or("").starts_with('.'))
                })
                .cloned()
                .collect::<Vec<_>>();
            if matches.is_empty() && !import.contains('*') {
                unresolved.push(import);
            }
            queue.extend(matches);
        }
        documents.insert(
            path.clone(),
            Document {
                path,
                checksum: digest(&content),
                content,
            },
        );
    }
    if unresolved.iter().any(|i| !snippet_names.contains(i)) {
        return Err(AppError::new(
            "An imported file/snippet could not be resolved. No configuration will be written.",
        ));
    }
    let documents = documents.into_values().collect::<Vec<_>>();
    let mut sites = Vec::new();
    for doc in &documents {
        sites.extend(caddy_parser::sites(&doc.path, &doc.content)?);
    }
    let mut graph = ConfigGraph {
        main: node.caddyfile.clone(),
        root,
        inventory: digest(&listing),
        documents,
        sites,
        checksum: String::new(),
    };
    graph.checksum = graph.hash();
    Ok(graph)
}

#[derive(Clone)]
pub struct Plan {
    pub node: Node,
    pub graph: ConfigGraph,
    pub changes: BTreeMap<String, String>,
    pub summary: String,
    pub created: std::time::Instant,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub token: String,
    pub summary: String,
    pub diff: String,
    pub validation: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRequest {
    pub expected: String,
    pub file: String,
    pub content: Option<String>,
    pub operation: String,
    pub start: Option<usize>,
    pub end: Option<usize>,
    pub domain: Option<DomainInput>,
}

pub fn build_change(
    graph: &ConfigGraph,
    request: &ChangeRequest,
) -> Result<BTreeMap<String, String>> {
    if graph.hash() != request.expected {
        return Err(AppError::coded(
            "CONFIG_CONFLICT",
            "Configuration changed since it was loaded. Reload before editing.",
        ));
    }
    let doc = graph
        .documents
        .iter()
        .find(|d| d.path == request.file)
        .ok_or_else(|| AppError::new("Selected file is outside the current import graph."))?;
    let content = match request.operation.as_str() {
        "editor" => request
            .content
            .clone()
            .ok_or_else(|| AppError::new("Configuration content is required."))?,
        "add" => format!(
            "{}\n{}",
            doc.content,
            caddy_parser::render_domain(
                request
                    .domain
                    .as_ref()
                    .ok_or_else(|| AppError::new("Domain form is required."))?
            )?
        ),
        "edit" | "delete" => {
            let site = graph
                .sites
                .iter()
                .find(|s| {
                    s.file == request.file
                        && Some(s.start) == request.start
                        && Some(s.end) == request.end
                })
                .ok_or_else(|| AppError::new("Site selection changed. Reload Domains."))?;
            if request.operation == "delete" {
                caddy_parser::replace(&doc.content, site.start..site.end, "")?
            } else {
                caddy_parser::edit_simple(
                    &doc.content,
                    site,
                    request
                        .domain
                        .as_ref()
                        .ok_or_else(|| AppError::new("Domain form is required."))?,
                )?
            }
        }
        _ => return Err(AppError::new("Unsupported configuration operation.")),
    };
    if content.len() > 1024 * 1024 {
        return Err(AppError::new("Configuration exceeds 1 MiB."));
    }
    caddy_parser::lex(&content)?;
    let mut addresses = HashSet::new();
    for file in &graph.documents {
        let text = if file.path == doc.path {
            &content
        } else {
            &file.content
        };
        for site in caddy_parser::sites(&file.path, text)? {
            for address in site.addresses {
                if !addresses.insert(address.to_ascii_lowercase()) {
                    return Err(AppError::new(format!("Duplicate site address: {address}")));
                }
            }
        }
    }
    Ok(BTreeMap::from([(doc.path.clone(), content)]))
}

pub fn staging(
    graph: &ConfigGraph,
    changes: &BTreeMap<String, String>,
    directory: &str,
) -> Result<(String, String)> {
    let mut script = format!("mkdir -p {}\n", shell_quote(directory));
    let paths = graph
        .documents
        .iter()
        .map(|d| d.path.clone())
        .collect::<HashSet<_>>();
    let snippet_names = graph
        .documents
        .iter()
        .filter_map(|d| caddy_parser::lex(changes.get(&d.path).unwrap_or(&d.content)).ok())
        .flatten()
        .filter(|t| t.depth == 0 && t.text.starts_with('(') && t.text.ends_with(')'))
        .map(|t| t.text[1..t.text.len() - 1].to_owned())
        .collect::<HashSet<_>>();
    for doc in &graph.documents {
        let mut text = changes.get(&doc.path).unwrap_or(&doc.content).clone();
        let mut imports = caddy_parser::imports(&text)?;
        let old_imports = caddy_parser::imports(&doc.content)?
            .into_iter()
            .map(|(_, p)| p)
            .collect::<HashSet<_>>();
        imports.reverse();
        for (range, import) in imports {
            if snippet_names.contains(&import) {
                continue;
            }
            let base = doc.path.rsplit_once('/').unwrap().0;
            let absolute = absolute(base, &import)?;
            if !old_imports.contains(&import) && !paths.contains(&absolute) {
                return Err(AppError::new("New file/glob imports must be loaded and reviewed before applying. Keep the existing import graph or explicitly add the file first."));
            }
            if !absolute.starts_with(&format!("{}/", graph.root)) {
                return Err(AppError::new(
                    "New imports outside the staged configuration tree are not allowed.",
                ));
            }
            let matcher = globset::GlobBuilder::new(&absolute)
                .literal_separator(true)
                .build()
                .map_err(|_| AppError::new("Invalid import glob."))?
                .compile_matcher();
            if !paths.iter().any(|p| matcher.is_match(p)) && !import.contains('*') {
                return Err(AppError::new("New file imports must already belong to the loaded graph. Reload after creating/importing files explicitly."));
            }
            let staged = format!(
                "{directory}/{}",
                absolute.strip_prefix(&format!("{}/", graph.root)).unwrap()
            );
            text = caddy_parser::replace(&text, range, &format!("\"{staged}\""))?;
        }
        let relative = doc
            .path
            .strip_prefix(&format!("{}/", graph.root))
            .ok_or_else(|| AppError::new("Invalid staged path."))?;
        let target = format!("{directory}/{relative}");
        let parent = target.rsplit_once('/').unwrap().0;
        script.push_str(&format!(
            "mkdir -p {}\nprintf '%s' '{}' | base64 -d > {}\n",
            shell_quote(parent),
            encode(&text),
            shell_quote(&target)
        ));
    }
    let main = format!(
        "{directory}/{}",
        graph
            .main
            .strip_prefix(&format!("{}/", graph.root))
            .unwrap()
    );
    Ok((script, main))
}

pub fn checksum_guard(graph: &ConfigGraph) -> String {
    let mut script = format!(
        "test \"$({} | sha256sum | cut -d ' ' -f1)\" = '{}' || exit 41\n",
        inventory_script(&graph.root),
        graph.inventory
    );
    for doc in &graph.documents {
        script.push_str(&format!(
            "test \"$(sha256sum -- {} | cut -d ' ' -f1)\" = '{}' || exit 41\n",
            shell_quote(&doc.path),
            doc.checksum
        ));
    }
    script
}

pub async fn prepare(state: &AppState, node: &Node, request: ChangeRequest) -> Result<Preview> {
    let remote = Remote::open(state, node).await?;
    let graph = load(&remote, node).await?;
    let changes = build_change(&graph, &request)?;
    let dir = format!("/tmp/sta-caddy-preview-{}", uuid::Uuid::new_v4());
    let (stage, main) = staging(&graph, &changes, &dir)?;
    // Preview artifacts are temporary and never used as the final live source.
    let script=format!("set -eu\numask 077\ntrap 'rm -rf -- {}' EXIT\n{}{}\ncaddy validate --config {} --adapter caddyfile 2>&1 || exit 42\n",shell_quote(&dir),checksum_guard(&graph),stage,shell_quote(&main));
    let validation = remote.checked(&script).await?;
    let mut diff = String::new();
    for (path, new) in &changes {
        let old = &graph
            .documents
            .iter()
            .find(|d| &d.path == path)
            .unwrap()
            .content;
        diff.push_str(
            &similar::TextDiff::from_lines(old, new)
                .unified_diff()
                .header(path, &format!("{path} (proposed)"))
                .to_string(),
        );
    }
    let token = uuid::Uuid::new_v4().to_string();
    let summary = format!("{} · {}", request.operation, request.file);
    let mut plans = state
        .plans
        .lock()
        .map_err(|_| AppError::new("Configuration plan storage is busy."))?;
    plans.retain(|_, p| p.created.elapsed().as_secs() < 900);
    if plans.len() >= 5 {
        return Err(AppError::new("Too many pending configuration previews."));
    }
    plans.insert(
        token.clone(),
        Plan {
            node: node.clone(),
            graph,
            changes,
            summary: summary.clone(),
            created: std::time::Instant::now(),
        },
    );
    Ok(Preview {
        token,
        summary,
        diff,
        validation,
    })
}
