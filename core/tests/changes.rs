use core_lib::changes::{apply, id, read};
use core_lib::rules::list;
use serde_json::{Value, json};

fn template() -> Value {
    json!({
        "outbounds": [{ "type": "direct", "tag": "DIRECT" }, { "type": "selector", "tag": "PROXY" }],
        "route": { "final": "PROXY", "rules": [
            { "action": "sniff" },
            { "domain_suffix": ["a.example"], "group": "Own", "action": "route", "outbound": "DIRECT" },
            { "domain_suffix": ["b.example"], "group": "Own", "note": "b", "action": "route", "outbound": "DIRECT" },
            { "domain_suffix": ["c.example"], "action": "route", "outbound": "PROXY" },
        ] },
    })
}

fn ids(t: &Value) -> Vec<String> {
    list(t).iter().map(|r| id(&r.key)).collect()
}

#[test]
fn makes_all_by_the_names_from_before() {
    let mut t = template();
    let ids = ids(&t);
    assert_eq!(ids[3], "final");
    let changes = read(&json!([
        { "op": "remove", "id": ids[0] },
        { "op": "note", "id": ids[1], "note": "work" },
        { "op": "match", "id": ids[1], "kind": "domain", "value": "x.example" },
        { "op": "target", "id": ids[1], "target": "REJECT" },
        { "op": "move", "id": ids[2], "before": ids[1] },
        { "op": "add_set", "name": "mine", "lines": "# two\n+.d.example\ne.example" },
        { "op": "add", "kind": "rule_set", "value": "mine", "target": "DIRECT", "note": "n", "group": "Own" },
        { "op": "describe_group", "name": "Own", "detail": "about" },
        { "op": "target", "id": "final", "target": "DIRECT" },
    ]))
    .unwrap();
    let told = apply(&mut t, &changes).unwrap();
    assert_eq!(told[0], "删除「域名 a.example」（走 直连）");
    assert_eq!(told[3], "「完整域名 x.example」：从 直连 改走 拦截");
    assert_eq!(told[4], "「域名 c.example」：移到「完整域名 x.example」前面");
    assert_eq!(told[5], "添加规则集「mine」：+.d.example、e.example");
    assert_eq!(told[8], "「其他流量」从 PROXY 改走 直连");
    let now: Vec<_> = list(&t).into_iter().map(|r| (r.value, r.target, r.note)).collect();
    let rule = |v: &str, t: &str, n: &str| (v.to_owned(), t.to_owned(), n.to_owned());
    let wanted = [
        rule("c.example", "PROXY", ""),
        rule("mine", "DIRECT", "n"),
        rule("x.example", "REJECT", "work"),
        rule("", "DIRECT", ""),
    ];
    assert_eq!(now, wanted);
    // Nothing of the names stays.
    assert!(t["route"]["rules"].as_array().unwrap().iter().all(|r| r.as_object().unwrap().keys().all(|k| k != "_id")));
}

#[test]
fn says_which_one_is_wrong() {
    let ids = ids(&template());
    let refused = |changes: Value| {
        let why = read(&changes).and_then(|c| apply(&mut template(), &c)).unwrap_err();
        format!("{why:#}")
    };
    let good = json!({ "op": "note", "id": ids[0], "note": "x" });
    for (bad, words) in [
        (json!({ "op": "remove", "id": "1-00000000" }), "重新读取"),
        (json!({ "op": "remove", "id": "final" }), "没有规则"),
        (json!({ "op": "target", "id": ids[0], "target": "none" }), "PROXY"),
        (json!({ "op": "add", "kind": "rule_set", "value": "none", "target": "DIRECT" }), "没有规则集"),
        (json!({ "op": "add_set", "name": "x" }), "其中一个"),
        (json!({ "op": "stop" }), "stop"),
        (json!({ "op": "remove", "id": ids[0], "extra": 1 }), "extra"),
    ] {
        let why = refused(json!([good, bad]));
        assert!(why.contains("第 2 项") && why.contains(words), "{why}");
    }
    assert!(refused(json!([])).contains("1 到"));
    // One that is gone by an earlier change is no longer there.
    let twice = json!([{ "op": "remove", "id": ids[0] }, { "op": "note", "id": ids[0], "note": "x" }]);
    assert!(refused(twice).contains("第 2 项"));
}

#[test]
fn tells_all_of_a_set_and_nothing_that_looks_like_more() {
    let mut t = template();
    let lines: Vec<String> = (0..9).map(|i| format!("s{i}.example")).collect();
    let changes = json!([
        { "op": "add_set", "name": "mine", "lines": lines.join("\n") },
        { "op": "note", "id": ids(&t)[0], "note": "ok\n\n2. nothing else" },
    ]);
    let told = apply(&mut t, &read(&changes).unwrap()).unwrap();
    assert!(lines.iter().all(|line| told[0].contains(line)), "{told:?}");
    assert!(told.iter().all(|text| !text.contains('\n')));
}
