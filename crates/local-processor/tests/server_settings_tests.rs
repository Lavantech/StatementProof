use std::path::PathBuf;

use statementproof_local_processor::{
    Configuration, ConfigurationProblem, HomeAddress, ServerSettings, known_hosts,
};

const KEY_FILE: &str = "assistant_key_file = \"/keys/assistant\"";

fn server(written: &str) -> Result<ServerSettings, ConfigurationProblem> {
    let folders = "statements = [\"/in\"]\noutbox = \"/out\"\nstate = \"/state\"";
    let text = format!("[workspaces.home]\n{folders}\n[server]\n{written}");
    Configuration::parse(&text).map(|configuration| configuration.server.unwrap())
}

#[test]
fn a_server_listens_on_this_computer_unless_the_owner_says_otherwise() {
    let settings = server(KEY_FILE).unwrap();
    assert_eq!(settings.listen, "127.0.0.1:8420".parse().unwrap());
    assert_eq!(settings.address, None);
    assert_eq!(
        settings.assistant_key_file,
        PathBuf::from("/keys/assistant")
    );

    let written = format!(
        "{KEY_FILE}\nlisten = \"0.0.0.0:9000\"\naddress = \"https://NAS.example.com:8443/\""
    );
    let settings = server(&written).unwrap();
    assert_eq!(settings.listen, "0.0.0.0:9000".parse().unwrap());
    let address = settings.address.unwrap();
    assert_eq!(address.url(), "https://nas.example.com:8443");
    assert_eq!(
        known_hosts(Some(&address)),
        ["localhost", "127.0.0.1", "[::1]", "nas.example.com"]
    );
    assert_eq!(known_hosts(None), ["localhost", "127.0.0.1", "[::1]"]);
}

#[test]
fn an_address_must_be_encrypted_and_name_only_a_server() {
    for address in [
        "http://nas.example.com",
        "nas.example.com",
        "https://",
        "https://nas.example.com/statementproof",
        "https://nas.example.com/?a=1",
        "https://owner:secret@nas.example.com",
        "",
    ] {
        assert_eq!(HomeAddress::parse(address), None, "{address}");
        let problem = server(&format!("{KEY_FILE}\naddress = \"{address}\"")).unwrap_err();
        assert_eq!(
            problem.to_string(),
            format!(
                "the address \"{address}\" under [server] must look like https://nas.example.com"
            )
        );
    }
}

#[test]
fn unclear_server_settings_are_refused() {
    assert_eq!(
        server("assistant_key_file = \"assistant\"").unwrap_err(),
        ConfigurationProblem::RelativePath(PathBuf::from("assistant"))
    );
    for written in [
        "",
        &format!("{KEY_FILE}\nlisten = \"8420\""),
        &format!("{KEY_FILE}\nport = 8420"),
    ] {
        assert!(matches!(
            server(written).unwrap_err(),
            ConfigurationProblem::Invalid(_)
        ));
    }
}
