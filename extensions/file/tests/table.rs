use mozaic_file::{ContentRef, Table};
use mozaic_test::Rig;
use mozaic_ui::Block;
use mozaic_wit_json::U64;
use mozaic_wit_json::WitResult;

const A_BIG_TABLE: usize = 3_000_000;

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_huge_csv_shows_its_first_rows_instead_of_running_the_reactor_out_of_fuel() {
    let rig = Rig::new(&["extensions/file"]);
    let mut text = String::from("id,name,note\n");
    for at in 0..A_BIG_TABLE {
        text.push_str(&format!("{at},person {at},a note about row {at}\n"));
    }
    let kept = rig.put("file-text", text.as_bytes());
    let content = ContentRef {
        hash: kept.hash,
        bytes: U64(kept.bytes),
    };
    let shown: WitResult<Vec<Block>, String> = rig.request(
        "panel:table",
        &Table {
            path: "/data/huge.csv".to_owned(),
            content,
        },
    );
    let WitResult::Ok { value: blocks } = shown else {
        panic!("the table wasn't answered: {shown:?}");
    };
    assert!(matches!(&blocks[0], Block::Table(table) if table.rows.len() == 1000));
    assert!(matches!(&blocks[1], Block::Caption { value } if value.starts_with("The first 1,000")));
}
