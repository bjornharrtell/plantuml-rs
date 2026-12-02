//! The label of a component link drawn as a node (`-[node]->`, `componentDiagramEdgeLabelStyle node`).

use plantuml_core::render;

/// The empty rectangle of a label drawn as a node: no fill, no stroke.
fn has_label_box(svg: &str) -> bool {
    svg.match_indices("<rect")
        .filter_map(|(i, _)| {
            let tag = &svg[i..];
            Some(&tag[..tag.find('>')?])
        })
        .any(|tag| tag.contains("stroke:none") && tag.contains("fill=\"none\""))
}

fn scene(arrow: &str, skinparam: &str) -> String {
    format!(
        "@startuml\n{skinparam}\ncomponent Client\ncomponent Server\nClient {arrow} Server : request\n@enduml"
    )
}

#[test]
fn node_keyword_splices_the_label_as_a_node() {
    let svg = render(&scene("-[node]->", "")).unwrap();
    assert!(svg.contains(">request</text>"), "{svg}");
    assert!(
        has_label_box(&svg),
        "the label has a node of its own: {svg}"
    );
}

#[test]
fn skinparam_turns_node_labels_on_and_nonode_opts_out() {
    let svg = render(&scene(
        "-->",
        "skinparam componentDiagramEdgeLabelStyle node",
    ))
    .unwrap();
    assert!(has_label_box(&svg), "{svg}");
    let svg = render(&scene("-[nonode]->", "")).unwrap();
    assert!(
        !has_label_box(&svg),
        "nonode keeps the label on the arrow: {svg}"
    );
    assert!(svg.contains(">request</text>"), "{svg}");
}

#[test]
fn hidden_links_keep_no_label_node() {
    let svg = render(&scene("-[hidden]->", "")).unwrap();
    assert!(!has_label_box(&svg), "{svg}");
    assert!(!svg.contains(">request</text>"), "{svg}");
}
