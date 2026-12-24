use super::*;
use rquickjs::{
    Context as JsContext, Module, Runtime,
    loader::{BuiltinLoader, BuiltinResolver},
};
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read, Write};
fn catalog() -> Result<Connection> {
    let db = Connection::open(data().join("plugins.sqlite3"))?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS packages(id TEXT PRIMARY KEY, manifest TEXT, digest TEXT, bundle BLOB)")?;
    Ok(db)
}
pub fn installed() -> Result<Vec<Value>> {
    let db = catalog()?;
    let mut q = db.prepare("SELECT manifest FROM packages ORDER BY id")?;
    let mut list = vec![];
    for row in q.query_map([], |r| r.get::<_, String>(0))? {
        list.push(serde_json::from_str(&row?)?)
    }
    Ok(list)
}
fn modules(bytes: &[u8]) -> Result<(Value, HashMap<String, String>)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    ensure!(zip.len() < 1024, "插件文件数量过多");
    let mut files = HashMap::new();
    let mut size = 0;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i)?;
        let name = f.name().to_owned();
        ensure!(f.enclosed_name().is_some(), "无效的插件路径");
        if !(name.ends_with(".js") || name.ends_with(".mjs") || name == "manggo.plugin.json") {
            continue;
        }
        let mut source = String::new();
        f.by_ref()
            .take(8 * 1024 * 1024 + 1)
            .read_to_string(&mut source)?;
        size += source.len();
        ensure!(
            source.len() <= 8 * 1024 * 1024 && size <= 16 * 1024 * 1024,
            "插件脚本过大"
        );
        ensure!(files.insert(name, source).is_none(), "插件包含重名脚本");
    }
    let m: Value = serde_json::from_str(
        &files
            .remove("manggo.plugin.json")
            .context("请选择原生 .mplugin 插件")?,
    )?;
    ensure!(
        m["manifestVersion"] == 1
            && m["runtime"]["api"] == "manggo.plugin.v1"
            && files.contains_key(s(&m["runtime"], "main")),
        "插件格式不支持"
    );
    for ident in std::iter::once(s(&m, "id")).chain(
        m["services"]
            .as_array()
            .context("插件缺少服务")?
            .iter()
            .map(|v| s(v, "id")),
    ) {
        ensure!(
            !ident.is_empty()
                && ident
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)),
            "插件标识无效"
        )
    }
    Ok((m, files))
}
pub fn install(p: &Path) -> Result<()> {
    ensure!(p.metadata()?.len() <= 128 * 1024 * 1024, "插件超过大小限制");
    let bytes = fs::read(p)?;
    let (m, _) = modules(&bytes)?;
    catalog()?.execute(
        "INSERT INTO packages VALUES(?,?,?,?)",
        params![
            s(&m, "id"),
            m.to_string(),
            format!("{:x}", Sha256::digest(&bytes)),
            bytes
        ],
    )?;
    Ok(())
}
pub fn remove(id: &str) -> Result<()> {
    catalog()?.execute("DELETE FROM packages WHERE id=?", [id])?;
    Ok(())
}
pub fn invoke(id: &str, kind: &str, args: Value) -> Result<Value> {
    ensure!(cfg!(target_os = "linux"), "此平台尚不支持隔离插件");
    let (pkg, service) = id
        .strip_prefix("mplugin:")
        .and_then(|v| v.split_once('/'))
        .context("插件标识无效")?;
    let (bytes, digest): (Vec<u8>, String) = catalog()?.query_row(
        "SELECT bundle,digest FROM packages WHERE id=?",
        [pkg],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    ensure!(
        format!("{:x}", Sha256::digest(&bytes)) == digest,
        "插件文件校验失败"
    );
    let (m, files) = modules(&bytes)?;
    let item = m["services"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["kind"] == kind && a["id"] == service)
        .context("缺少插件服务")?;
    let request =
        json!({"files":files,"main":m["runtime"]["main"],"entry":item["entry"],"args":args});
    let exe = std::env::current_exe()?;
    let libs = Command::new("/usr/bin/ldd").arg(&exe).output()?;
    ensure!(libs.status.success(), "无法加载隔离环境");
    let mut cmd = Command::new("/usr/bin/prlimit");
    cmd.args([
        "--cpu=12",
        "--nofile=64",
        "--fsize=0",
        "--core=0",
        "--",
        "/usr/bin/bwrap",
        "--unshare-all",
        "--unshare-user",
        "--die-with-parent",
        "--new-session",
        "--disable-userns",
        "--cap-drop",
        "ALL",
        "--clearenv",
        "--ro-bind",
    ])
    .arg(exe)
    .args([
        "/runtime/worker",
        "--dev",
        "/dev",
        "--proc",
        "/proc",
        "--chdir",
        "/runtime",
    ]);
    for path in String::from_utf8(libs.stdout)?
        .split_whitespace()
        .filter(|p| p.starts_with('/') && Path::new(p).is_file())
    {
        cmd.args(["--ro-bind", path, path]);
    }
    let mut worker = cmd
        .args(["/runtime/worker", "--plugin-worker"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()?;
    worker
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(&request)?)?;
    let out = worker.wait_with_output()?;
    ensure!(
        out.status.success(),
        "插件运行失败，请检查隔离环境及插件兼容性"
    );
    Ok(serde_json::from_slice(&out.stdout)?)
}
pub fn worker() -> Result<()> {
    let req: Value = serde_json::from_reader(std::io::stdin().take(100 * 1024 * 1024))?;
    let rt = Runtime::new()?;
    rt.set_memory_limit(128 * 1024 * 1024);
    rt.set_max_stack_size(1024 * 1024);
    let mut loader = BuiltinLoader::default();
    let mut resolver = BuiltinResolver::default();
    for (name, body) in req["files"].as_object().context("插件文件缺失")? {
        resolver.add_module(name.clone());
        loader.add_module(
            name.clone(),
            body.as_str().context("插件格式错误")?.as_bytes().to_vec(),
        );
    }
    rt.set_loader(resolver, loader);
    let ctx = JsContext::full(&rt)?;
    let src = format!(
        r#"import * as plugin from {};
 let value;
 const options={{config:{{}},sharedConfig:{{}},setResult(v){{value=v}},manggo:{{copyToClipboard(t){{value={{clipboard:t}}}}}}}};
 const result=await plugin[{}](...{},options);
 globalThis.output=JSON.stringify(result??value??null);"#,
        req["main"], req["entry"], req["args"]
    );
    let out = ctx.with(|ctx| -> rquickjs::Result<String> {
        Module::evaluate(ctx.clone(), "bridge.mjs", src)?.finish::<()>()?;
        ctx.globals().get("output")
    })?;
    ensure!(out.len() < 32 * 1024 * 1024, "插件结果过大");
    println!("{out}");
    Ok(())
}
