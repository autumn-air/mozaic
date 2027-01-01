use mozaic_test::Rig;
use mozaic_web::{Name, Open, Show, Titled};
use mozaic_wit_json::WitResult;

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_page_opens_beside_the_panel_it_was_asked_on_unless_told_where() {
    let rig = Rig::new(&["extensions/web"]);
    for beside in [None, Some("panel:other".to_owned())] {
        let shown = rig.request(
            "panel:claude",
            &Show {
                url: "localhost:4201".to_owned(),
                beside,
            },
        );
        assert_eq!(shown, WitResult::Ok { value: () });
    }
    let besides: Vec<Option<String>> = rig
        .shown_panels()
        .into_iter()
        .map(|panel| panel.beside)
        .collect();
    assert_eq!(
        besides,
        [
            Some("panel:claude".to_owned()),
            Some("panel:other".to_owned())
        ]
    );
}

fn named(rig: &Rig) -> String {
    let stream = "panel:web";
    rig.request(
        stream,
        &Open {
            url: "localhost:4201".to_owned(),
        },
    );
    let titled = |title: &str| {
        rig.request(
            stream,
            &Titled {
                title: title.to_owned(),
            },
        )
    };
    titled("Your cart");
    titled("Your cart");
    rig.query(stream, &Name {})
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_panel_takes_its_pages_title_unless_you_name_panels_by_site() {
    assert_eq!(named(&Rig::new(&["extensions/web"])), "Your cart");
    let by_site = "[extensions.\"mozaic:web\"]\nname-panels-by = \"site\"\n";
    assert_eq!(
        named(&Rig::with_settings(&["extensions/web"], by_site)),
        "localhost:4201"
    );
}
