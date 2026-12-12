use skrynia_tools::sdk::MODULE;

const P0_CHILD: &str = include_str!("fixtures/p0_child_echo.wat");
const P2_ECHO: &str = include_str!("fixtures/p2_echo.wat");

#[test]
fn direct_child_wat_uses_fixed_kernel_imports_and_skrynia_main() {
    for source in [P0_CHILD, P2_ECHO] {
        let engine = wasmi::Engine::default();
        let module = wasmi::Module::new(&engine, wat::parse_str(source).unwrap()).unwrap();
        let imports: Vec<_> = module.imports().map(|i| (i.module(), i.name())).collect();
        assert_eq!(imports, vec![(MODULE, "read"), (MODULE, "write")]);
        assert!(module.exports().any(|e| e.name() == "skrynia_main"));
        assert!(module.exports().any(|e| e.name() == "memory"));
        assert!(!module.exports().any(|e| e.name() == "_start"));
    }
}
