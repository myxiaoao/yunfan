//! What providers write to their users as nodes: the traffic that is left, the end of the plan, their address.
//!
//! Most of them lead to a real server, so a test finds nothing wrong with them, and an automatic group would
//! use one. And as their names change with each update, each would have the kernel load its config anew.

use super::Node;
use fancy_regex::Regex;
use std::sync::LazyLock;

static NOTICE: LazyLock<Regex> = LazyLock::new(|| {
    let words = [
        r"剩余(流量|时间|天数)|流量剩余|下次重置",
        r"(套餐|订阅|服务|会员)(已)?(到期|过期)|(到期|过期)(时间|日期)|有效期",
        r"官网|官方(网站|网址)|(最新|备用|永久)(网址|地址|域名)|发布页|https?://|\bt\.me/",
        r"(交流|用户|官方|电报|TG|QQ)群|(官方|电报|TG)频道",
        r"^\W*(建议|提示|温馨提示|注意|公告|通知)\s*[:：]",
        r"\b(traffic|data) (left|remaining|reset)\b|\bremaining traffic\b|^\W*(traffic|expir(e|es|ed|y|ation)( date)?)\s*[:：]",
    ];
    Regex::new(&format!("(?i){}", words.join("|"))).expect("valid pattern")
});

/// Takes the notices out of what a provider gave, and gives their words. When nothing else would be left, the
/// names say nothing: some have the provider's address in each.
pub fn split(nodes: Vec<Node>) -> (Vec<Node>, Vec<String>) {
    let is_notice = |n: &Node| NOTICE.is_match(&n.name).unwrap_or(false);
    if nodes.iter().all(is_notice) {
        return (nodes, vec![]);
    }
    let (notices, nodes): (Vec<Node>, Vec<Node>) = nodes.into_iter().partition(is_notice);
    (nodes, notices.into_iter().map(|n| n.name).collect())
}
