//! Elements of other diagram types in a class diagram (`allowmixing`), issue #6.

use plantuml_core::render;

#[test]
fn allowmixing_accepts_a_rectangle_beside_a_class() {
    let svg =
        render("@startuml\nallowmixing\nclass A\nrectangle \"oi\" as o\nA --> o\n@enduml").unwrap();
    assert!(svg.contains(">A</text>"), "{svg}");
    assert!(svg.contains(">oi</text>"), "{svg}");
}

#[test]
fn allowmixing_accepts_a_rectangle_alone() {
    let svg = render("@startuml\nallowmixing\nrectangle \"oi\" as o\n@enduml").unwrap();
    assert!(svg.contains(">oi</text>"), "{svg}");
}

#[test]
fn a_mixed_element_is_refused_without_allowmixing() {
    for keyword in ["rectangle \"oi\" as o", "component c", "actor a", "state S"] {
        let source = format!("@startuml\nclass A\n{keyword}\n@enduml");
        let error = render(&source).expect_err(keyword).to_string();
        assert!(
            error.contains("Use 'allowmixing' if you want to mix classes and other UML elements."),
            "{keyword}: {error}"
        );
    }
}

#[test]
fn the_mix_prefix_needs_no_allowmixing() {
    let svg = render("@startuml\nmix_rectangle \"oi\" as o\nclass A\n@enduml").unwrap();
    assert!(svg.contains(">oi</text>"), "{svg}");
    assert!(svg.contains(">A</text>"), "{svg}");
}

#[test]
fn a_description_diagram_is_unaffected() {
    let svg = render("@startuml\nrectangle \"oi\" as o\nactor a\n@enduml").unwrap();
    assert!(
        svg.contains(">oi</text>") && svg.contains(">a</text>"),
        "{svg}"
    );
}

#[test]
fn mixed_elements_keep_their_own_drawing() {
    let svg = render(
        "@startuml\nallowmixing\nclass A\nstate S\ncomponent c\ndatabase db\nfile \"renderer\" {\n  rectangle \"oi\" as o\n}\n@enduml",
    )
    .unwrap();
    for text in ["A", "S", "c", "db", "renderer", "oi"] {
        assert!(
            svg.contains(&format!(">{text}</text>")),
            "{text} missing: {svg}"
        );
    }
}
