//! Issue #3: with `skinparam groupInheritance`, both ends of a self association must reach the visible class
//! inside the padded node (upstream plantuml#3023, fixed by plantuml#3029).

use plantuml_core::render;

const DIAGRAM: &str = "@startuml\nskinparam groupInheritance 2\nhide empty members\nhide circle\nUsuario <|-- Cliente\nUsuario <|-- Administrador : {completa,disjunta}\nUsuario \"0..*\" -- \"0..*\" Usuario : recomienda >\n@enduml";

/// Attributes of the first tag starting at `at` (an opening angle bracket).
fn attributes(svg: &str, at: usize) -> &str {
    let tag = &svg[at..];
    &tag[..tag.find('>').unwrap_or(tag.len())]
}

fn number(tag: &str, key: &str) -> Option<f64> {
    tag.split_once(&format!(" {key}=\""))?
        .1
        .split_once('"')?
        .0
        .parse()
        .ok()
}

/// The id of the entity group named `name`, and the `(x, y, width, height)` of its first rectangle.
fn entity(svg: &str, name: &str) -> (String, (f64, f64, f64, f64)) {
    let at = svg
        .find(&format!("data-qualified-name=\"{name}\""))
        .expect("entity group");
    let open = svg[..at].rfind("<g").expect("entity tag");
    let tag = attributes(svg, open);
    let id = tag
        .split_once(" id=\"")
        .expect("entity id")
        .1
        .split_once('"')
        .expect("entity id end")
        .0
        .to_string();
    let rect = attributes(
        svg,
        open + svg[open..].find("<rect").expect("entity rectangle"),
    );
    let (x, y, w, h) = (
        number(rect, "x").expect("x"),
        number(rect, "y").expect("y"),
        number(rect, "width").expect("width"),
        number(rect, "height").expect("height"),
    );
    (id, (x, y, w, h))
}

/// The path data of the association that joins `entity` to itself.
fn self_link_path(svg: &str, entity: &str) -> String {
    let needles = [
        format!("data-entity-1=\"{entity}\" data-entity-2=\"{entity}\""),
        format!("data-entity-2=\"{entity}\" data-entity-1=\"{entity}\""),
    ];
    let at = needles
        .iter()
        .find_map(|needle| svg.find(needle))
        .expect("self association");
    let open = svg[..at].rfind("<g").expect("link group");
    let group = &svg[open..];
    let group = &group[..group.find("</g>").expect("end of the link group")];
    let path = &group[group.find("<path").expect("self association path")..];
    let d = path.split_once(" d=\"").expect("path data").1;
    d[..d.find('"').expect("path data end")].to_string()
}

/// The two ends of a path made of `M`/`C` segments.
fn endpoints(d: &str) -> ((f64, f64), (f64, f64)) {
    let numbers: Vec<f64> = d
        .split(|c: char| c == ' ' || c == ',' || c.is_ascii_alphabetic())
        .filter_map(|n| n.parse().ok())
        .collect();
    assert!(numbers.len() >= 8, "complete curve: {d}");
    let last = numbers.len() - 2;
    ((numbers[0], numbers[1]), (numbers[last], numbers[last + 1]))
}

/// True when `point` lies on the border of `rect`.
fn is_on_border(rect: (f64, f64, f64, f64), point: (f64, f64)) -> bool {
    const EPSILON: f64 = 0.75;
    let (rx, ry, w, h) = rect;
    let (x, y) = point;
    x >= rx - EPSILON
        && x <= rx + w + EPSILON
        && y >= ry - EPSILON
        && y <= ry + h + EPSILON
        && ((x - rx).abs() <= EPSILON
            || (x - (rx + w)).abs() <= EPSILON
            || (y - ry).abs() <= EPSILON
            || (y - (ry + h)).abs() <= EPSILON)
}

/// The number of `<line>` connectors that join `point` to the border of `rect`, or 0 when `point` is on it.
fn connectors_to_border(svg: &str, rect: (f64, f64, f64, f64), point: (f64, f64)) -> usize {
    const EPSILON: f64 = 0.75;
    let (rx, ry, w, h) = rect;
    let on_border = |p: (f64, f64)| {
        let (x, y) = p;
        x >= rx - EPSILON
            && x <= rx + w + EPSILON
            && y >= ry - EPSILON
            && y <= ry + h + EPSILON
            && ((x - rx).abs() <= EPSILON
                || (x - (rx + w)).abs() <= EPSILON
                || (y - ry).abs() <= EPSILON
                || (y - (ry + h)).abs() <= EPSILON)
    };
    if on_border(point) {
        return 0;
    }
    let same = |p: (f64, f64), q: (f64, f64)| (p.0 - q.0).abs() < 0.05 && (p.1 - q.1).abs() < 0.05;
    svg.match_indices("<line")
        .filter(|(i, _)| {
            let tag = attributes(svg, *i);
            let (Some(x1), Some(y1), Some(x2), Some(y2)) = (
                number(tag, "x1"),
                number(tag, "y1"),
                number(tag, "x2"),
                number(tag, "y2"),
            ) else {
                return false;
            };
            let (a, b) = ((x1, y1), (x2, y2));
            (same(point, a) && on_border(b)) || (same(point, b) && on_border(a))
        })
        .count()
}

fn assert_self_link_connected(source: &str) {
    let svg = render(source).expect("renders");
    let (id, rect) = entity(&svg, "Usuario");
    let d = self_link_path(&svg, &id);
    for (i, end) in [endpoints(&d).0, endpoints(&d).1].iter().enumerate() {
        let connectors = connectors_to_border(&svg, rect, *end);
        // a padded node needs one connector per end; without padding the end is on the border itself
        let expected = usize::from(connectors != 0 || !is_on_border(rect, *end));
        assert_eq!(
            connectors, expected,
            "end {i} at {end:?} reaches the class through {connectors} connectors: {d}"
        );
    }
}

#[test]
fn grouped_self_link_connects_both_ends() {
    assert_self_link_connected(DIAGRAM);
}

#[test]
fn horizontal_grouped_self_link_connects_both_ends() {
    assert_self_link_connected(
        &DIAGRAM.replace("@startuml\n", "@startuml\nleft to right direction\n"),
    );
}

#[test]
fn ungrouped_self_link_still_connects_both_ends() {
    assert_self_link_connected(&DIAGRAM.replace("skinparam groupInheritance 2\n", ""));
}

#[test]
fn self_link_below_grouping_threshold_still_connects_both_ends() {
    assert_self_link_connected(&DIAGRAM.replace("groupInheritance 2", "groupInheritance 3"));
}
