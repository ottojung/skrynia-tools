use super::*;

impl Host {
    /// Files, links, counters and log agree with the rows.
    pub fn check(&self) {
        let named = self
            .texts("SELECT version FROM objects UNION SELECT version FROM publications ORDER BY 1");
        let files = fs::read_dir(self.path("versions")).unwrap();
        let mut files: Vec<_> = files
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        files.sort();
        assert_eq!(named, files, "{} version files", self.name);
        let rows = self.texts("SELECT key||' '||sha256 FROM publications ORDER BY key");
        let public = self.public().into_iter();
        let public: Vec<_> = public.map(|(k, b)| format!("{k} {}", digest(&b))).collect();
        assert_eq!(rows, public, "{} public tree", self.name);
        self.check_log();
    }

    fn check_log(&self) {
        let conn = self.conn();
        let count = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
        let h = self.state();
        assert_eq!(h.changed, count("SELECT count(*) FROM change_log"));
        let total: i64 = TABLES
            .iter()
            .map(|t| count(&format!("SELECT count(*) FROM {}", t.name)))
            .sum();
        assert_eq!(h.rows, total, "{} row count", self.name);
        assert_eq!(count("SELECT count(*) FROM pragma_foreign_key_check"), 0);
        let oldest = count("SELECT coalesce(min(sequence),0) FROM change_log");
        assert!(oldest > h.pruned || h.changed == 0);
    }
}
