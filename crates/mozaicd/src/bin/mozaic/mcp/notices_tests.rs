use super::*;

#[derive(Default)]
struct Told {
    said: Vec<String>,
    deaf: bool,
}

impl Told {
    fn heard(&mut self, said: String) -> anyhow::Result<()> {
        anyhow::ensure!(!self.deaf, "nobody answers");
        self.said.push(said);
        Ok(())
    }
}

impl Inbox for Told {
    async fn raise(&mut self, notice: &Notice) -> anyhow::Result<()> {
        self.heard(format!("raise {}", notice.key))
    }

    async fn clear(&mut self, key: &str) -> anyhow::Result<()> {
        self.heard(format!("clear {key}"))
    }
}

fn notice(key: &str, mark: &str) -> Notice {
    Notice {
        key: key.into(),
        title: "title".into(),
        detail: "detail".into(),
        mark: mark.into(),
    }
}

async fn settled(raised: &mut Raised, now: &[Notice]) -> Vec<String> {
    let mut told = Told::default();
    settle(raised, now, &mut told).await;
    told.said
}

#[tokio::test]
async fn a_line_is_raised_once_again_when_it_changes_and_cleared_when_it_goes() {
    let mut raised = Raised::new();
    let first = [notice("a", "1")];
    assert_eq!(settled(&mut raised, &first).await, ["raise a"]);
    assert!(settled(&mut raised, &first).await.is_empty());
    assert_eq!(settled(&mut raised, &[notice("a", "2")]).await, ["raise a"]);
    assert_eq!(settled(&mut raised, &[]).await, ["clear a"]);
    assert!(settled(&mut raised, &[]).await.is_empty());
    assert_eq!(settled(&mut raised, &first).await, ["raise a"]);
}

#[tokio::test]
async fn what_the_inbox_didnt_take_is_tried_again() {
    let mut raised = Raised::new();
    let mut deaf = Told {
        deaf: true,
        ..Told::default()
    };
    settle(&mut raised, &[notice("a", "1")], &mut deaf).await;
    assert!(raised.is_empty());
    raised.insert("b".into(), "1".into());
    settle(&mut raised, &[], &mut deaf).await;
    assert_eq!(settled(&mut raised, &[]).await, ["clear b"]);
}

#[test]
fn what_was_raised_is_kept_between_servers_and_a_broken_file_raises_again() {
    let folder = tempfile::tempdir().unwrap();
    assert!(read(folder.path()).is_empty());
    let raised = Raised::from([("a".to_owned(), "1".to_owned())]);
    keep(folder.path(), &raised).unwrap();
    assert_eq!(read(folder.path()), raised);
    std::fs::write(folder.path().join(RAISED), "{").unwrap();
    assert!(read(folder.path()).is_empty());
}

#[tokio::test]
async fn only_one_server_settles_the_inbox_at_a_time() {
    let folder = tempfile::tempdir().unwrap();
    let first = turn(folder.path()).await.unwrap();
    let waited = tokio::time::timeout(Duration::from_millis(200), turn(folder.path())).await;
    assert!(waited.is_err());
    drop(first);
    assert!(turn(folder.path()).await.is_some());
}

#[test]
fn a_saved_script_whose_name_a_tool_took_says_so_once() {
    let saved = crate::mcp::saved::Saved {
        name: "queue_next".into(),
        description: "Lists.".into(),
        language: "javascript".into(),
        extension: None,
        script: "return 1;".into(),
        uses: Vec::new(),
        changes: Vec::new(),
        inputs: Vec::new(),
    };
    let notice = Notice::shadowed(&saved);
    assert_eq!(notice.key, "saved-script-clash/queue_next");
    assert!(notice.title.contains("queue_next"), "{}", notice.title);
    assert!(notice.detail.contains("Extensions"), "{}", notice.detail);
}
