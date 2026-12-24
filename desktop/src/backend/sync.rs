use super::*;
use rusqlite::{OptionalExtension, params};
use std::{collections::BTreeSet, io::Write, process::Stdio};
type Words = BTreeSet<[String; 2]>;
fn process(tool: &str, args: &[&str], body: Option<&Value>) -> Result<Vec<u8>> {
    let mut child = Command::new(tool)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("请安装并授权 {tool}"))?;
    if let Some(v) = body {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(&serde_json::to_vec(v)?)?
    }
    let out = child.wait_with_output()?;
    ensure!(
        out.status.success(),
        "{tool} 请求失败，请检查授权与远端路径"
    );
    Ok(out.stdout)
}
fn gist(path: &str, body: Option<&Value>) -> Result<Value> {
    let mut args = vec!["api", path];
    if body.is_some() {
        args.extend([
            "-X",
            if path == "gists" { "POST" } else { "PATCH" },
            "--input",
            "-",
        ])
    }
    let doc: Value = serde_json::from_slice(&process("gh", &args, body)?)?;
    ensure!(
        doc["public"] == false && doc["truncated"] != true,
        "需要完整的私密 Gist"
    );
    Ok(doc)
}
fn words(db: &rusqlite::Connection) -> Result<Words> {
    let mut q = db.prepare("SELECT source,result FROM entries WHERE vocabulary=1")?;
    Ok(q.query_map([], |r| Ok([r.get(0)?, r.get(1)?]))?
        .collect::<rusqlite::Result<Words>>()?)
}
fn merge(base: &Words, before: &Words, cloud: &Words) -> Words {
    let mut desired = cloud.clone();
    desired.extend(before.difference(base).cloned());
    for pair in base.difference(before) {
        desired.remove(pair);
    }
    desired
}
pub fn links() -> Result<Value> {
    let file = config().join("vocabulary-sync.json");
    if file.exists() {
        read_json(&file)
    } else {
        Ok(json!({}))
    }
}
impl Host {
    pub fn sync_words(&mut self, r: &Value) -> Result<Value> {
        let p = s(r, "panel");
        let kind = p.strip_prefix("remote:").context("未知同步位置")?;
        let mut links = links()?;
        let mut target = s(&links, kind).to_owned();
        match s(r, "cmd") {
            "create_gist" if kind == "gist" => {
                let v = gist(
                    "gists",
                    Some(
                        &json!({"public":false,"description":"韩梅梅生词库","files":{"README.txt":{"content":"韩梅梅生词库同步版本"}}}),
                    ),
                )?;
                target = s(&v, "id").to_string()
            }
            "submit" => target = s(&r["fields"], "remote").trim().to_owned(),
            "sync" => {}
            _ => bail!("未知同步请求"),
        }
        let git = kind == "gist";
        let mut files = json!({});
        let dest;
        let mut names: Vec<String> = if git {
            ensure!(
                (20..=64).contains(&target.len()) && target.chars().all(|c| c.is_ascii_hexdigit()),
                "Gist ID 无效"
            );
            dest = format!("gists/{target}");
            files = gist(&dest, None)?["files"].clone();
            files
                .as_object()
                .context("远端文件列表不完整")?
                .keys()
                .cloned()
                .collect()
        } else {
            let (name, path) = target
                .split_once(':')
                .context("请填写已授权的 rclone 远端路径")?;
            ensure!(
                !name.starts_with('-')
                    && !name.is_empty()
                    && !path.contains("..")
                    && (kind != "s3" || !path.is_empty()),
                "远端路径无效"
            );
            let remotes = String::from_utf8(process("rclone", &["listremotes", "--long"], None)?)?;
            ensure!(
                remotes
                    .lines()
                    .any(|l| l.split_whitespace().eq([&format!("{name}:"), kind])),
                "远端类型不匹配"
            );
            dest = format!("{}/hanmeimei-vocabulary", target.trim_end_matches('/'));
            process("rclone", &["mkdir", &dest], None)?;
            String::from_utf8(process(
                "rclone",
                &["lsf", "--files-only", "--max-depth", "1", &dest],
                None,
            )?)?
            .lines()
            .map(String::from)
            .collect()
        };
        if r["cmd"] != "sync" {
            links[kind] = json!(target);
            atomic(
                &config().join("vocabulary-sync.json"),
                &serde_json::to_vec(&links)?,
            )?;
            return self.panel(p);
        }
        let re = regex::Regex::new(r"^vocab-[0-9]{12}-[a-f0-9]{32}\.json$")?;
        names.retain(|n| re.is_match(n));
        names.sort();
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(data().join("vocabulary-sync.lock"))?;
        lock.try_lock()?;
        let scope = format!("{kind}:{target}");
        self.db.execute_batch("CREATE TABLE IF NOT EXISTS vocabulary_sync(scope TEXT PRIMARY KEY,baseline TEXT NOT NULL)")?;
        let prev: Option<String> = self
            .db
            .query_row(
                "SELECT baseline FROM vocabulary_sync WHERE scope=?",
                [&scope],
                |r| r.get(0),
            )
            .optional()?;
        let base: Words = serde_json::from_str(prev.as_deref().unwrap_or("[]"))?;
        let before = words(&self.db)?;
        let mut cloud = Words::new();
        for name in &names {
            check()?;
            let doc: Value = if git {
                ensure!(
                    files[name]["truncated"] != true,
                    "远端版本不完整，已停止同步"
                );
                serde_json::from_str(s(&files[name], "content"))?
            } else {
                serde_json::from_slice(&process(
                    "rclone",
                    &["cat", &format!("{dest}/{name}")],
                    None,
                )?)?
            };
            ensure!(doc["format"] == 1, "远端版本不兼容");
            for row in serde_json::from_value::<Words>(doc["remove"].clone())? {
                cloud.remove(&row);
            }
            cloud.extend(serde_json::from_value::<Words>(doc["add"].clone())?);
        }
        let desired = merge(&base, &before, &cloud);
        if desired != cloud || names.is_empty() {
            let num = names.last().map_or(0, |v| v[6..18].parse::<u64>().unwrap()) + 1;
            let (id, at): (String, String) = self.db.query_row(
                "SELECT lower(hex(randomblob(16))),strftime('%Y-%m-%dT%H:%M:%SZ','now')",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let file = format!("vocab-{num:012}-{id}.json");
            let doc = json!({"format":1,"at":at,"add":desired.difference(&cloud).collect::<Vec<_>>(),"remove":cloud.difference(&desired).collect::<Vec<_>>()});
            if git {
                gist(
                    &dest,
                    Some(&json!({"files":{(file):{"content":doc.to_string()}}})),
                )?;
            } else {
                process("rclone", &["rcat", &format!("{dest}/{file}")], Some(&doc))?;
            }
        }
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let now = words(&tx)?;
        let merged = merge(&before, &now, &desired);
        for row in now.difference(&merged) {
            tx.execute(
                "DELETE FROM entries WHERE vocabulary=1 AND source=? AND result=?",
                params![row[0], row[1]],
            )?;
        }
        for row in merged.difference(&now) {
            tx.execute("INSERT INTO entries(vocabulary,kind,source,result) VALUES(1,'input-translation',?,?)",params![row[0],row[1]])?;
        }
        tx.execute(
            "INSERT OR REPLACE INTO vocabulary_sync VALUES(?,?)",
            params![scope, serde_json::to_string(&desired)?],
        )?;
        tx.commit()?;
        Ok(json!({"status":format!("已同步 {} 条生词",merged.len())}))
    }
}
#[test]
fn merge_concurrent() {
    let w = |t: &str| [t.to_string(), String::new()];
    let base = Words::from([w("a")]);
    let local = Words::from([w("b")]);
    let cloud = Words::from([w("a"), w("c")]);
    assert_eq!(merge(&base, &local, &cloud), Words::from([w("b"), w("c")]))
}
