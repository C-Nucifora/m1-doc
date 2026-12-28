//! End-to-end checks for project-owned CAN inventory in every output format.
use assert_cmd::Command;
use std::fs;
use std::path::Path;

const PROJECT: &str = r#"<Project>
  <Component Classname="BuiltIn.GroupCompound" Name="Root.Demo"/>
  <Component Classname="BuiltIn.Channel" Name="Root.Demo.Speed"><Props Type="f32" Security="Tune"/></Component>
  <Component Classname="BuiltIn.FuncUser" Name="Root.Demo.Update" Filename="Update.m1scr"/>
</Project>"#;

fn database(bus: &str) -> String {
    format!(
        r#"<DBC><ComponentStream><List>
      <Component Classname="BuiltIn.CAN.DBC" Name="{bus}"/>
      <Component Classname="BuiltIn.CAN.Message" Name="{bus}.Status">
        <Props CANId="19B" DLC="8"/>
      </Component>
      <Component Classname="BuiltIn.CAN.Signal" Name="{bus}.Status.Rate">
        <Props Type="u16" Qty="rpm" StartBit="10" Length="10" Multiplier="0.5" Offset="0"/>
      </Component>
    </List></ComponentStream></DBC>"#
    )
}

fn generate(root: &Path, out: &str, format: &str) -> Command {
    let mut command = Command::cargo_bin("m1-doc").unwrap();
    command.current_dir(root).args([
        "--project",
        "Project.m1prj",
        "--out",
        out,
        "--format",
        format,
    ]);
    command
}

#[test]
fn only_the_selected_project_contributes_scripts_and_can_inventory() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("Project.m1prj"), PROJECT).unwrap();
    fs::create_dir(root.join("can")).unwrap();
    fs::write(root.join("can/Valve.M1DBC"), database("Valve")).unwrap();
    fs::write(root.join("Pump.m1dbc"), database("Pump")).unwrap();
    for sub in ["Archive", ".git"] {
        fs::create_dir(root.join(sub)).unwrap();
        fs::write(root.join(sub).join("Other.m1dbc"), database("Other")).unwrap();
        fs::write(root.join(sub).join("Update.m1scr"), "Out = 99;").unwrap();
    }
    fs::write(root.join("Archive/PROJECT.M1PRJ"), PROJECT).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(root, root.join("cycle")).unwrap();
        std::os::unix::fs::symlink(root.join("Archive/Other.m1dbc"), root.join("linked.m1dbc"))
            .unwrap();
    }

    generate(root, "reference", "both")
        .args(["--source-base", "https://example.org/code"])
        .assert()
        .success();
    for ext in ["md", "html"] {
        let page = fs::read_to_string(root.join(format!("reference/Valve.{ext}"))).unwrap();
        for field in ["Valve.Status", "0x19B", "Rate", "rpm"] {
            assert!(page.contains(field), "{field} missing in {ext}");
        }
        assert!(!page.contains("Project.m1prj#L"));
        assert!(!root.join(format!("reference/Other.{ext}")).exists());
    }
    generate(root, "data", "json").assert().success();
    let first = fs::read_to_string(root.join("data/m1-doc.json")).unwrap();
    for field in [
        "Pump.Status.Rate",
        "Valve.Status.Rate",
        "\"id\": 411",
        "\"start_bit\": 16",
        "\"multiplier\": 0.5",
    ] {
        assert!(first.contains(field), "{field} missing from inventory");
    }
    assert!(!first.contains("Other.Status"));
    assert!(!first.contains("Update.m1scr"));
    generate(root, "data", "json").assert().success();
    assert_eq!(
        first,
        fs::read_to_string(root.join("data/m1-doc.json")).unwrap()
    );
    generate(root, "restricted", "json")
        .args(["--only-security", "Tune"])
        .assert()
        .success();
    let scoped = fs::read_to_string(root.join("restricted/m1-doc.json")).unwrap();
    assert!(!scoped.contains("Valve.Status"));
    assert!(scoped.contains("Root.Demo.Speed"));
}

#[test]
fn a_malformed_database_cannot_replace_a_previous_inventory() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("Project.m1prj"), PROJECT).unwrap();
    fs::write(root.join("Bus.m1dbc"), database("Pump")).unwrap();
    generate(root, "data", "json").assert().success();
    let file = root.join("data/m1-doc.json");
    let before = fs::read(&file).unwrap();
    fs::write(root.join("Bus.m1dbc"), "<broken").unwrap();
    let error = generate(root, "data", "json").assert().code(1);
    assert!(String::from_utf8_lossy(&error.get_output().stderr).contains("Bus.m1dbc"));
    assert_eq!(fs::read(file).unwrap(), before);
}

#[test]
fn automatic_selection_stays_in_the_nearest_revision() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("Project.m1prj"), PROJECT).unwrap();
    fs::write(root.join("Outer.m1dbc"), database("Outer")).unwrap();
    let inner = root.join("Revision");
    fs::create_dir_all(inner.join("Scripts")).unwrap();
    fs::write(inner.join("PROJECT.M1PRJ"), PROJECT).unwrap();
    fs::write(inner.join("Inner.m1dbc"), database("Inner")).unwrap();
    Command::cargo_bin("m1-doc")
        .unwrap()
        .current_dir(inner.join("Scripts"))
        .env_remove("M1_PROJECT")
        .args(["--out", "data", "--format", "json"])
        .assert()
        .success();
    let json = fs::read_to_string(inner.join("Scripts/data/m1-doc.json")).unwrap();
    assert!(json.contains("Inner.Status"));
    assert!(!json.contains("Outer.Status"));
}
