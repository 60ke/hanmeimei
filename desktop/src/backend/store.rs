use super::*;
use rusqlite::{Connection, OptionalExtension, params};
use std::io::Read;
pub fn open() -> Result<Connection> {
    fs::create_dir_all(data())?;
    let db = Connection::open(data().join("records.sqlite3"))?;
    db.busy_timeout(Duration::from_secs(8))?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS entries(id INTEGER PRIMARY KEY,vocabulary INTEGER NOT NULL,kind TEXT NOT NULL,source TEXT NOT NULL,result TEXT NOT NULL,time TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
 CREATE TABLE IF NOT EXISTS images(entry_id INTEGER PRIMARY KEY,png BLOB NOT NULL);
 CREATE TRIGGER IF NOT EXISTS purge_image AFTER DELETE ON entries BEGIN DELETE FROM images WHERE entry_id=OLD.id; END;
 CREATE UNIQUE INDEX IF NOT EXISTS saved_words ON entries(source,result) WHERE vocabulary=1;
 CREATE TABLE IF NOT EXISTS retention(id INTEGER PRIMARY KEY CHECK(id=1),maximum INTEGER NOT NULL);
 CREATE TABLE IF NOT EXISTS options(kind TEXT PRIMARY KEY,enabled INTEGER NOT NULL);")?;
    Ok(db)
}
impl Host {
    pub fn add(&self, t: &str, result: &str, kind: &str, book: bool) -> Result<()> {
        if t.trim().is_empty() && result.trim().is_empty() {
            return Ok(());
        }
        self.db.execute("INSERT OR IGNORE INTO entries(vocabulary,kind,source,result) SELECT ?1,?2,?3,?4 WHERE ?1 OR COALESCE((SELECT enabled FROM options WHERE kind=?2),?5)",params![book,kind,t,result,!matches!(kind,"screenshot-recognition"|"screenshot"|"pin")])?;
        if !book {
            self.db.execute("DELETE FROM entries WHERE vocabulary=0 AND id IN (SELECT id FROM entries WHERE vocabulary=0 ORDER BY id DESC LIMIT -1 OFFSET COALESCE((SELECT maximum FROM retention WHERE id=1),1000))",[])?;
        }
        Ok(())
    }
    pub fn records(&self, r: &Value) -> Result<Value> {
        let book = r["value"] == "book";
        let query = s(r, "query");
        if let Some(id) = r["delete"].as_i64() {
            self.db.execute(
                "DELETE FROM entries WHERE vocabulary=? AND id=?",
                params![book, id],
            )?;
        }
        let mut page = r["page"].as_u64().unwrap_or(0).min(1000000);
        let mut stmt=self.db.prepare("SELECT id,kind,source,result,datetime(time,'localtime') FROM entries WHERE vocabulary=?1 AND (instr(lower(source),lower(?2)) OR instr(lower(result),lower(?2))) ORDER BY id DESC LIMIT 21 OFFSET ?3")?;
        loop {
            let mut rows = stmt.query(params![book, query, page * 20])?;
            let (mut ids, mut images, mut records) = (vec![], vec![], vec![]);
            while let Some(row) = rows.next()? {
                if ids.len() == 20 {
                    return Ok(
                        json!({"section":r["value"],"ids":ids,"image_ids":images,"records":records,"page":page,"more":true}),
                    );
                }
                let id: i64 = row.get(0)?;
                ids.push(id);
                if matches!(row.get::<_, String>(1)?.as_str(), "pin" | "screenshot") {
                    images.push(id)
                }
                records.push([row.get::<_, String>(2)?, row.get(3)?, row.get(4)?]);
            }
            if ids.is_empty() && page > 0 {
                page -= 1;
                continue;
            }
            return Ok(
                json!({"section":r["value"],"ids":ids,"image_ids":images,"records":records,"page":page,"more":false}),
            );
        }
    }
}
fn ipa(bytes: &[u8]) -> HashMap<String, String> {
    let mut t = String::new();
    flate2::read::GzDecoder::new(bytes)
        .read_to_string(&mut t)
        .expect("bundled IPA");
    t.lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(k, v)| (k.into(), v.into()))
        .collect()
}
static US: LazyLock<HashMap<String, String>> =
    LazyLock::new(|| ipa(include_bytes!("../../../vendor/ipa/en.tsv.gz")));
static UK: LazyLock<HashMap<String, String>> =
    LazyLock::new(|| ipa(include_bytes!("../../../vendor/ipa/en-GB.tsv.gz")));
pub fn lookup(t: &str) -> Result<Value> {
    let word = t.to_ascii_lowercase();
    let mut entry = json!({"word":word,"us":US.get(&word).map_or("",String::as_str),"uk":UK.get(&word).map_or("",String::as_str),"meaning":"","phrases":[]});
    for (file, table) in [
        ("ecdict-28.sqlite3", "stardict"),
        ("ecdict.sqlite3", "entries"),
    ] {
        let p = data().join("dictionaries").join(file);
        if !p.is_file() {
            continue;
        }
        let db = Connection::open_with_flags(p, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        if let Some(def)=db.query_row(&format!("SELECT translation FROM {table} WHERE word=? COLLATE NOCASE AND translation != ''"),[&word],|r|r.get::<_,String>(0)).optional()?{
 entry["meaning"]=json!(def.replace("\\n","\n"));
 let mut q=db.prepare(&format!("SELECT word,translation FROM {table} WHERE word LIKE ? AND translation != '' LIMIT 4"))?;
 for pair in q.query_map([format!("{word} %")],|r|Ok([r.get::<_,String>(0)?,r.get::<_,String>(1)?.replace("\\n","\n").lines().next().unwrap_or("").to_string()]))?{entry["phrases"].as_array_mut().unwrap().push(json!(pair?))}
 break
 }
    }
    Ok(json!({"entry":entry}))
}
