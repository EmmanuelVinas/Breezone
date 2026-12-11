//! Applied migrations must never change: SQLx stores their checksum and refuses to start if a
//! migration file differs from the one applied on an existing database (even a comment).
//! Add new migrations instead, and append their hash here.

use sha2::{Digest, Sha256};

const APPLIED: &[(&str, &str)] = &[
    ("0001_init.sql", "d5287b0f98595a94c63fbb34b5811f7260135f8ac9ecb8101df1397ed31fee29"),
    ("0002_cloud_sync.sql", "7e7d9907b4f9f41af1aba089ea3f8bf8af839235a1e03895ea64d8d5d4fc24ff"),
    ("0003_installation_access.sql", "a961b87945dae191d40f6e451d78904a8ad6a66c1e175bd85afa72fe4ad02e56"),
    ("0004_federation.sql", "03b882a1b66c158d19d4a3f9873bc613076b4f88499c2bfb1f5671e7790bdef0"),
    ("0005_routine_origin.sql", "1c19d7d213b51fd5e74cce9fa0d732db9cc532dd1bb5ad17dfd41c3a3c4c1a2d"),
    ("0006_airzone_schedules.sql", "305dbe6efbe1dc6c6ecd273dce1888d13b2562acd0ec86b28854e0c6de2ba8d2"),
    ("0007_timers.sql", "190e858a202f25ce277aae97f4a868032ff8d3a0d831508086b2dc2530951086"),
    ("0008_routines_on_demand.sql", "cbc51332cbf9b9aa39524f0f8e89c05cf4846fbbfec6514cbef243144acfdebb"),
    ("0009_signed_pairing.sql", "5be35fca82e8e11723e6e3c799ea357a123b4a7f0cf91f710136f26ff10bfb4c"),
    ("0010_federation_v2.sql", "6c5226bd7af97dc40f20e3c8fa0171ef7957e9cd55d99025d4c9c18dad6e12bd"),
    ("0011_user_access.sql", "68eba7a16d3e94990d75ee65ecebc391c900e8db9ab15d2da249c3e936627f7e"),
    ("0012_node_exclusions.sql", "b4c9b9ad3dd7e258b5bf167d34520e76e2b61b416cfbaf8d6b690059cc7cf9ac"),
    ("0013_user_rights.sql", "05b762c66ba9d38b1a095da56e1d6584d3f7638bf03e5cce7ee3c886ca78c289"),
    ("0014_languages.sql", "de771077740cd94aaf4c7629cca12883a68b468e9ebe541a7ecdce865d29effc"),
    ("0015_installation_rights.sql", "907cad13e1aa809cd27a71a5985f54659d385933bb0d563157f49f777dfda4f0"),
    ("0016_demand_and_air_quality.sql", "d3ad3a5d199a523f47e061b45230c88a3d1e6694ee7599d4c2579ee9324c741b"),
    ("0017_peer_capabilities.sql", "9b135c73021f66192d96bc83809f27a49791847a25c22d4e1b7af77484684831"),
    ("0018_rooms_and_devices.sql", "f673b07b67d64f5d68c0a5f22244642d82a51eb5304a65af4d3172d51e3b4681"),
    ("0019_sources.sql", "1e334192fed4df620ff24b6d4cbfeb790e82b295da0d935f2193082514f94503"),
    ("0020_device_roles.sql", "d15bb293b5ee824cb1de8cfac0f5957dc5bdd0f905bb15c431962424b9df704f"),
    ("0021_device_samples.sql", "5ab08c8f201231378a1cafa686c9c998fdb38a932a694439e73fa23d18c83fe2"),
    ("0022_source_secrets.sql", "6b3d19191833e0e6acd2f7d7d199bf9d38e716aa0d834e2f9e3c2fd61c311f24"),
    ("0023_history_rollups.sql", "2ca9523c6c660c77eb9c3e0d1e23e1a863d6dde00e887a4fc9a30bd7957e274e"),
    ("0024_zone_daily.sql", "45f3dd70b866812cc24a259440eeea1f76b1bb66cea571365452a77973f35c6c"),
    ("0025_outdoor_samples.sql", "93c7627255b9e28f0c43c65514a30f21be238f8c157a65b9f8eec64229013348"),
    ("0026_installation_place.sql", "43720e691176822cb6f0b77f524015b9d701fb0957fc703f5b45b20f1e4b2e03"),
    ("0027_room_icons.sql", "2b8579f3e153fce3b0e1bfe6bacace45e68ab5d5f5108653460a4411ce091c77"),
    ("0028_automations.sql", "e1c4434c8920921179ea115dbf96dcb778e8f37bef2796d3d45f78e31faadf86"),
    ("0029_automation_match.sql", "64a22929763d3214ab0862660807ca53e0474d623cd8287f580a81221180cc41"),
    ("0030_automation_runs.sql", "bd7b8a6e203f8e0ad8142710b97ecf1bc1c1c1713822b1f77193c0c82dd8aac5"),
    ("0031_presence.sql", "cf7e18aa3c5895e0905343e486a66c4dd4bf3151e8a8d77d165a532e7bf18c97"),
    ("0032_installation_weather.sql", "f224c7e38f580271f8cd1bfb44d8650039764765bb6584754a2def596b602881"),
    ("0033_surplus.sql", "2d50614ab66df8190e850da57bbc68d7e05d316c33f909e4656105bd6f379481"),
    ("0034_automation_over.sql", "051801a2c9addc39b59bb141ea2f009e170281f94498ebaf36111028a9842852"),
    ("0035_dashboards.sql", "619155a3d90b18139c6433dce69d6749843b713dc3a23a7480b9f258b64aff11"),
    ("0036_electricity_price.sql", "525f40b62d7fd06dfdb8f35cf95d1e4f21e2d6023c9824572c284d42dce064d8"),
    ("0037_day_colors.sql", "4d3902c62b6347ade841b4edb1eebca80ab7892dceac8864fbb1c66f7576a3da"),
    ("0038_contract_offpeak.sql", "f4c466e78e514327b84e1d870f620337ebda487af04cf20d535b82b321424d48"),
    ("0039_dashboard_pages.sql", "976f99dee26edd7f839bb1bf0e4b9c21f36a6e4175f850f3c9496f4152689f83"),
    ("0040_contract_per_installation.sql", "50af7fe6c4d18eb426368985a0a89187bccbb475491699b656dbdafd0ce5d8fc"),
    ("0041_device_access.sql", "23c10add7c4c8bcd5b340ee30c97b5e6934878e82e2fafc14e1e4f5833b184b5"),
    ("0042_accounts.sql", "22e8708420ccfe59300af3b127711fe1a6e5bf8bcfdaaa87a8a0cb6e6a1b49c1"),
    ("0043_accounts_enabled.sql", "d9f64f5be5a7b6e3db41499555a747322bc6087bf76c34425af1383e3f491be0"),
    ("0044_surplus_climate.sql", "e210df3e4447333652975a8034b755cbf98c2b01af67eaec9f4e44ab61289436"),
    ("0045_modules.sql", "4ef1c50473f9cbd86cdb3ca84dddcb2aeb8e354737cd73cb11d1bd5551d885b6"),
    ("0046_module_store.sql", "8872be63b32ae54e99a0c85ff135491317891039589d8fb9ce323714ff2b5e55"),
    ("0047_module_repositories.sql", "26d5c8e532e64a904f750d3ca551581d0c863b19ee478e29b900efefefb08bf6"),
    ("0048_charge_profiles.sql", "3aefe3d5695439982338886e31920031162355adca0e0d0c7017155fa6b6f35d"),
    ("0049_api_tokens.sql", "9c20c19af03169f9dc1bfeaf53f77811036627ad34c14e00a806dc55e4283f23"),
    ("0050_charge_profiles_power.sql", "8f90adad22e4dc106c42099a8028c97f24f51cd83fa771721bba8ba37fbc0d92"),
    ("0051_automation_priority.sql", "2a1540c2bfc2890c854e7e4d6cf2607f926e7d289053e7ff1da33ca593eff939"),
    ("0052_charge_now_timer.sql", "1fed8ab0984acefee59a05697c39625870e012834767bf581c43405b2b879647"),
    ("0053_charge_now_power_schedule.sql", "4de12a653cc3d57aed8e977668127db23702673f17cc1d4e17a5d585aa636e33"),
    ("0054_share_parts.sql", "c017fa432ba24b16e9ec3f7a98b93d8a5bcb61e5609a0ace73692863fc671f87"),
    ("0055_one_grid_measure.sql", "d81c4b94f3957605f0bb83852822e86d09b754fe356eb42eb62fd7b7d8d84571"),
    ("0056_energy_label.sql", "596518d68e8faca51606ba2d768eca70271c2c0b419b7820b6a043aef529abb3"),
    ("0057_device_source_name.sql", "ae9647533f434a150afae30cd9d9259831c9968b6360886fbeab49139f93372e"),
    ("0058_web_theme.sql", "099646324f65558d44a9c4c795c143695dcf53561f9ca90677b68bebac64afa8"),
    ("0059_news_and_first_steps.sql", "48ce98d74270eb3e27e5e1a85d09ba9996b3c05b98513121f8f1284de1f8ad00"),
    ("0060_plug_settings.sql", "832aa3763145d9d2de71b8ee79bd78acd90dabe742111febca885e76b89e29a2"),
    ("0061_weather_primary.sql", "9a87f8bc62da5930f7754ffad4338bd460c70138e824eedc53391c9865087c1c"),
    ("0062_cover_apart.sql", "889b8e8618cea178cacfaa1205b857c50390e29b6bbda3e8de5803294b1693b2"),
    ("0063_contract_module.sql", "c3ee4a30b6f95fc074e11456ee13bef011baa7f21244cba660bebf55dc0d7111"),
];

#[test]
fn applied_migrations_are_unchanged() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    let mut files: Vec<String> =
        std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned())).filter(|n| n.ends_with(".sql")).collect();
    files.sort();
    for (name, hash) in APPLIED {
        let content = std::fs::read(dir.join(name)).unwrap_or_else(|_| panic!("{name} was removed"));
        assert_eq!(hex::encode(Sha256::digest(&content)), *hash, "{name} was modified: add a new migration instead");
    }
    let known: Vec<&str> = APPLIED.iter().map(|(n, _)| *n).collect();
    for f in &files {
        assert!(known.contains(&f.as_str()), "new migration {f}: append its SHA-256 to APPLIED");
    }
}
