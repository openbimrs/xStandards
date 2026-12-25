//! Zoning plans written for these tests: none is, or quotes, a real plan or
//! an official sample.

use openbim_xplanung::{
    Bound, Document, Error, Flat, Location, Quantity, Shape, Stipulations, Version,
};

const AREA: &str = "<position><gml:Polygon><gml:exterior><gml:LinearRing>\
    <gml:posList>0 0 40 0 40 30 0 30 0 0</gml:posList>\
    </gml:LinearRing></gml:exterior></gml:Polygon></position>";

fn document(version: Version, features: &str) -> String {
    let mut members = String::new();
    for f in features.split("---") {
        members += "<gml:featureMember>";
        members += f;
        members += "</gml:featureMember>";
    }
    format!(
        "<?xml version='1.0' encoding='UTF-8'?>\
         <XPlanAuszug xmlns='{}' xmlns:gml='http://www.opengis.net/gml/3.2' xmlns:xlink='http://www.w3.org/1999/xlink'\
         \n gml:id='doc'><gml:boundedBy><gml:Envelope srsName='EPSG:25832'><gml:lowerCorner>0 0</gml:lowerCorner>\
         <gml:upperCorner>40 30</gml:upperCorner></gml:Envelope></gml:boundedBy>{members}</XPlanAuszug>",
        version.namespace()
    )
}

fn read(version: Version, features: &str) -> Document {
    let d = Document::read(document(version, features).as_bytes()).unwrap();
    assert_eq!(d.version, version);
    // Every fixture survives writing, and writing is stable.
    let text = d.write().unwrap();
    let again = Document::read(text.as_bytes()).unwrap();
    assert_eq!(again, d);
    assert_eq!(again.write().unwrap(), text);
    d
}

fn only(version: Version, inside: &str) -> Stipulations {
    let d = read(
        version,
        &format!("<BP_BaugebietsTeilFlaeche gml:id='a'>{inside}{AREA}</BP_BaugebietsTeilFlaeche>"),
    );
    d.stipulations(&d.features[0])
}

#[test]
fn a_limit_says_whether_it_is_a_maximum_a_minimum_or_prescribed() {
    for v in Version::ALL {
        let s = only(
            v,
            "<GRZ>0.4</GRZ><GFZmin>0.3</GFZmin><GFZmax>0.8</GFZmax><Zzwingend>3</Zzwingend><Z_Ausn>4</Z_Ausn>\
             <GR uom='m2'>120</GR><Fmin uom='urn:adv:uom:m2'>500</Fmin><MaxZahlWohnungen>2</MaxZahlWohnungen>",
        );
        let got: Vec<_> = s
            .limits
            .iter()
            .map(|l| (l.quantity, l.bound, l.value))
            .collect();
        assert_eq!(
            got,
            [
                (Quantity::CoverageRatio, Bound::Maximum, 0.4),
                (Quantity::FloorAreaRatio, Bound::Minimum, 0.3),
                (Quantity::FloorAreaRatio, Bound::Maximum, 0.8),
                (Quantity::FullStoreys, Bound::Exact, 3.0),
                (Quantity::FullStoreys, Bound::MaximumByException, 4.0),
                (Quantity::CoverageArea, Bound::Maximum, 120.0),
                (Quantity::PlotArea, Bound::Minimum, 500.0),
                (Quantity::Dwellings, Bound::Maximum, 2.0),
            ]
        );
        assert!(s.issues.is_empty() && s.uninterpreted.is_empty(), "{s:?}");
    }
}

#[test]
fn a_value_that_cannot_be_right_is_an_issue_and_no_limit() {
    let s = only(
        Version::V6_1,
        "<GRZ>0,4</GRZ><Z>2.5</Z><GR uom='ha'>1</GR><GF>300</GF><GFZ>-1</GFZ><BMZ/><VF uom='m2'>NaN</VF>",
    );
    assert!(s.limits.is_empty(), "{:?}", s.limits);
    let named: Vec<_> = s.issues.iter().map(|i| i.property.as_str()).collect();
    assert_eq!(named, ["GRZ", "Z", "GR", "GF", "GFZ", "VF"]);
}

#[test]
fn a_height_without_a_point_of_the_building_bounds_the_feature_not_the_building() {
    let s = only(
        Version::V6_1,
        "<hoehenangabe><XP_Hoehenangabe><hoehenbezug>2000</hoehenbezug><bezugspunkt>2000</bezugspunkt>\
         <h uom='m'>9.5</h></XP_Hoehenangabe></hoehenangabe>\
         <hoehenangabe><XP_Hoehenangabe><hoehenbezug>2500</hoehenbezug><hMin uom='m'>-3</hMin><hMax uom='m'>12</hMax>\
         </XP_Hoehenangabe></hoehenangabe>\
         <hoehenangabe><XP_Hoehenangabe><abweichenderHoehenbezug>Kanaldeckel 7</abweichenderHoehenbezug>\
         <abweichenderBezugspunkt>Attika</abweichenderBezugspunkt><hZwingend uom='m'>6</hZwingend></XP_Hoehenangabe></hoehenangabe>",
    );
    assert_eq!(s.heights.len(), 2);
    let ridge = &s.heights[0];
    assert_eq!((ridge.bound, ridge.metres), (Bound::Maximum, 9.5));
    assert_eq!(ridge.point.as_ref().unwrap().meaning, Some("ridge"));
    assert_eq!(ridge.datum.as_ref().unwrap().meaning, Some("ground"));
    let parapet = &s.heights[1];
    assert_eq!(
        (parapet.bound, parapet.point.is_none()),
        (Bound::Exact, true)
    );
    assert_eq!(parapet.point_text.as_deref(), Some("Attika"));
    assert_eq!(parapet.datum_text.as_deref(), Some("Kanaldeckel 7"));
    assert_eq!(s.height_ranges.len(), 1);
    assert_eq!(
        (s.height_ranges[0].from, s.height_ranges[0].to),
        (Some(-3.0), Some(12.0))
    );
}

#[test]
fn codes_that_changed_their_meaning_are_read_by_version() {
    let binding = |v, code: &str| {
        let s = only(v, &format!("<rechtscharakter>{code}</rechtscharakter>"));
        (s.legal_character.unwrap().meaning, s.binding)
    };
    assert_eq!(
        binding(Version::V5_4, "1000"),
        (Some("stipulation"), Some(true))
    );
    assert_eq!(
        binding(Version::V6_1, "1000"),
        (Some("stipulation"), Some(true))
    );
    assert_eq!(binding(Version::V5_4, "3000"), (Some("note"), Some(false)));
    assert_eq!(
        binding(Version::V6_0, "3000"),
        (Some("land_use_plan"), Some(false))
    );
    assert_eq!(binding(Version::V5_4, "5000"), (Some("label"), Some(false)));
    assert_eq!(binding(Version::V6_1, "7000"), (Some("label"), Some(false)));
    assert_eq!(binding(Version::V6_1, "9998"), (Some("unknown"), None));
    assert_eq!(binding(Version::V6_1, "1234"), (None, None));
    assert_eq!(only(Version::V6_1, "").binding, None);
}

#[test]
fn unknown_codes_and_properties_are_kept_and_named() {
    let s = only(
        Version::V6_1,
        "<bauweise>7777</bauweise><besondereArtDerBaulNutzung>1450</besondereArtDerBaulNutzung>\
         <zugunstenVon>Stadt</zugunstenVon><kuenftig><Neu/></kuenftig>",
    );
    let c = s.construction.unwrap();
    assert_eq!((c.code.as_str(), c.meaning), ("7777", None));
    assert_eq!(
        s.building_area.unwrap().meaning,
        Some("village_residential")
    );
    assert_eq!(s.uninterpreted, ["kuenftig", "zugunstenVon"]);
}

#[test]
fn roofs_are_alternatives_and_5_4_may_put_one_on_the_area() {
    let s = only(
        Version::V6_1,
        "<dachgestaltung><BP_Dachgestaltung><DNmin uom='grad'>35</DNmin><DNmax uom='grad'>45</DNmax>\
         <dachform>3100</dachform><dachform>3200</dachform></BP_Dachgestaltung></dachgestaltung>\
         <dachgestaltung><BP_Dachgestaltung><dachform>1000</dachform></BP_Dachgestaltung></dachgestaltung>",
    );
    assert_eq!(s.roofs.len(), 2);
    let shapes: Vec<_> = s.roofs[0]
        .shapes
        .iter()
        .map(|c| c.meaning.unwrap())
        .collect();
    assert_eq!(shapes, ["gable", "hipped"]);
    assert_eq!(
        s.roofs[0]
            .pitch
            .iter()
            .map(|l| (l.bound, l.value))
            .collect::<Vec<_>>(),
        [(Bound::Minimum, 35.0), (Bound::Maximum, 45.0)]
    );
    let s = only(
        Version::V5_4,
        "<DNZwingend uom='grad'>30</DNZwingend><dachform>3100</dachform>",
    );
    assert_eq!(
        (s.roofs.len(), s.roofs[0].pitch[0].bound),
        (1, Bound::Exact)
    );
}

#[test]
fn a_plan_with_its_editions_changes_and_texts() {
    let new = read(
        Version::V6_1,
        "<BP_Plan gml:id='p'><gml:name>nicht dieser</gml:name><name>Am Hang</name><nummer>12</nummer>\
         <bezugshoehe uom='m'>210.5</bezugshoehe>\
         <wurdeGeaendertVonPlan><XP_VerbundenerPlan><planName>Am Hang, 1. Aenderung</planName>\
         <aenderungsArt>3000</aenderungsArt></XP_VerbundenerPlan></wurdeGeaendertVonPlan>\
         <raeumlicherGeltungsbereich><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>0 0 40 0 40 30 0 0</gml:posList>\
         </gml:LinearRing></gml:exterior></gml:Polygon></raeumlicherGeltungsbereich><texte xlink:href='#t'/>\
         <gemeinde><XP_Gemeinde><ags>99999999</ags><gemeindeName>Musterstadt</gemeindeName></XP_Gemeinde></gemeinde>\
         <planArt>10001</planArt><rechtsstand>4000</rechtsstand><inkrafttretensDatum>2001-02-03</inkrafttretensDatum>\
         <versionBauNVO><XP_GesetzlicheGrundlage><name>BauNVO</name><datum>1990-01-23</datum></XP_GesetzlicheGrundlage></versionBauNVO>\
         <bereich xlink:href='#b'/></BP_Plan>\
         ---<XP_TextAbschnitt gml:id='t'><schluessel>1.1</schluessel><text>Zul\u{e4}ssig sind &lt; 3 Stellpl\u{e4}tze.</text>\
         <rechtscharakter>1000</rechtscharakter></XP_TextAbschnitt>",
    );
    let p = &new.plans()[0];
    assert_eq!(
        (p.name.as_deref(), p.number.as_deref()),
        (Some("Am Hang"), Some("12"))
    );
    assert_eq!(p.municipalities[0].ags.as_deref(), Some("99999999"));
    assert_eq!(p.status.as_ref().unwrap().meaning, Some("in_force"));
    assert_eq!(p.in_force_since.as_deref(), Some("2001-02-03"));
    assert_eq!(
        p.baunvo.as_ref().unwrap().date.as_deref(),
        Some("1990-01-23")
    );
    assert_eq!(p.reference_height, Some(210.5));
    assert_eq!(
        p.changed_by[0].change.as_ref().unwrap().meaning,
        Some("replaced")
    );
    assert_eq!(
        (p.sections.as_slice(), p.texts.as_slice()),
        (&["b".to_owned()][..], &["t".to_owned()][..])
    );
    assert_eq!(
        new.dangling(),
        [("p".to_owned(), "bereich".to_owned(), "b".to_owned())]
    );
    assert_eq!(
        new.texts()[0].text.as_deref(),
        Some("Zul\u{e4}ssig sind < 3 Stellpl\u{e4}tze.")
    );

    let old = read(
        Version::V5_4,
        "<BP_Plan gml:id='p'><name>Alt</name><wurdeGeaendertVon><XP_VerbundenerPlan><rechtscharakter>2000</rechtscharakter>\
         </XP_VerbundenerPlan></wurdeGeaendertVon><versionBauNVODatum>1977-09-15</versionBauNVODatum></BP_Plan>",
    );
    let p = &old.plans()[0];
    assert_eq!(
        p.changed_by[0].change.as_ref().unwrap().meaning,
        Some("replaced")
    );
    assert_eq!(
        p.baunvo.as_ref().unwrap().date.as_deref(),
        Some("1977-09-15")
    );
}

#[test]
fn what_holds_at_a_position() {
    let d = read(
        Version::V6_0,
        &format!(
            "<BP_BaugebietsTeilFlaeche gml:id='a'>{AREA}<GRZ>0.4</GRZ></BP_BaugebietsTeilFlaeche>\
             ---<BP_UeberbaubareGrundstuecksFlaeche gml:id='u'><position><gml:Polygon><gml:exterior><gml:LinearRing>\
             <gml:posList>5 5 20 5 20 20 5 20 5 5</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></position>\
             <Z>2</Z></BP_UeberbaubareGrundstuecksFlaeche>\
             ---<BP_BauGrenze gml:id='g'><position><gml:LineString><gml:posList>5 5 20 5</gml:posList></gml:LineString></position>\
             <bautiefe uom='m'>14</bautiefe></BP_BauGrenze>\
             ---<BP_GruenFlaeche gml:id='kaputt'><position><gml:Polygon/></position></BP_GruenFlaeche>"
        ),
    );
    let ids = |x, y| -> Vec<(String, Location)> {
        d.at(x, y, 0.002)
            .0
            .into_iter()
            .map(|(f, l)| (f.id().unwrap().to_owned(), l))
            .collect()
    };
    assert_eq!(
        ids(10.0, 10.0),
        [
            ("a".to_owned(), Location::Inside),
            ("u".to_owned(), Location::Inside)
        ]
    );
    assert_eq!(ids(5.0, 10.0)[1].1, Location::Boundary);
    assert_eq!(ids(30.0, 25.0).len(), 1);
    assert_eq!(ids(50.0, 5.0), []);
    let unread = d.at(50.0, 5.0, 0.002).1;
    assert!(
        unread.len() == 1 && unread[0].property.contains("kaputt"),
        "{unread:?}"
    );
    let rules = d.rules_at(10.0, 10.0, 0.002);
    assert_eq!((rules.features.len(), rules.issues.len()), (2, 1));
    assert_eq!(rules.features[1].stipulations.limits[0].value, 2.0);
    let line = d.geometry(d.feature("g").unwrap()).unwrap().unwrap();
    assert!(matches!(line.shape, Shape::Curves(_)));
    assert_eq!(
        line.flat(0.01).unwrap(),
        Flat::MultiLineString(vec![vec![[5.0, 5.0], [20.0, 5.0]]])
    );
    assert_eq!(
        line.epsg(),
        Some(25832),
        "the reference system comes from the envelope"
    );
    assert_eq!(
        d.stipulations(d.feature("g").unwrap()).limits[0].quantity,
        Quantity::BuildingDepth
    );
}

#[test]
fn a_service_answer_becomes_an_extract() {
    let ns = Version::V6_0.namespace();
    let d = Document::read(
        format!(
            "<wfs:FeatureCollection xmlns:wfs='http://www.opengis.net/wfs/2.0' xmlns:gml='http://www.opengis.net/gml/3.2' \
             xmlns:x='{ns}' timeStamp='2026-01-01T00:00:00Z' numberMatched='2' numberReturned='2'>\
             <wfs:boundedBy><gml:Envelope srsName='EPSG:25833'/></wfs:boundedBy>\
             <wfs:member><x:BP_Plan gml:id='p'><x:name>Dienst</x:name></x:BP_Plan></wfs:member>\
             <wfs:additionalObjects><wfs:SimpleFeatureCollection><wfs:member><x:BP_Bereich gml:id='b'/></wfs:member>\
             </wfs:SimpleFeatureCollection></wfs:additionalObjects></wfs:FeatureCollection>"
        )
        .as_bytes(),
    )
    .unwrap();
    assert_eq!(
        (d.version, d.features.len(), d.srs().as_deref()),
        (Version::V6_0, 2, Some("EPSG:25833"))
    );
    let text = d.write().unwrap();
    assert!(
        text.contains("<xplan:XPlanAuszug")
            && !text.contains("numberMatched")
            && !text.contains("wfs"),
        "{text}"
    );
    assert!(
        text.contains("gml:id=\"extract\""),
        "the schema wants an identifier: {text}"
    );
    assert_eq!(Document::read(text.as_bytes()).unwrap(), d);
}

#[test]
fn a_feature_without_a_member_around_it_is_a_feature() {
    let text = document(Version::V5_3, "<BP_Plan gml:id='p'/>")
        .replace("</XPlanAuszug>", "<BP_BauGrenze gml:id='g'/></XPlanAuszug>");
    let d = Document::read(text.as_bytes()).unwrap();
    assert!(d.feature("g").is_some());
    assert_eq!(d.write().unwrap().matches("featureMember>").count(), 4);
}

#[test]
fn foreign_documents_are_refused_by_name() {
    let read = |s: String| Document::read(s.as_bytes());
    assert!(matches!(
        read("<html/>".to_owned()),
        Err(Error::NotXPlanGml { .. })
    ));
    assert!(matches!(
        read("<wfs:FeatureCollection xmlns:wfs='http://www.opengis.net/wfs/2.0'/>".to_owned()),
        Err(Error::NotXPlanGml { .. })
    ));
    assert!(matches!(
        read("<XPlanAuszug xmlns='http://www.xplanung.de/xplangml/9/0'/>".to_owned()),
        Err(Error::UnsupportedVersion { .. })
    ));
    let mixed = document(
        Version::V6_1,
        "<BP_Plan xmlns='http://www.xplanung.de/xplangml/5/4'/>",
    );
    assert!(matches!(read(mixed), Err(Error::MixedVersions { .. })));
}

#[test]
fn before_6_0_each_family_of_plans_has_its_own_legal_characters() {
    let binding = |class: &str, code: &str| {
        let d = read(
            Version::V5_3,
            &format!("<{class} gml:id='a'><rechtscharakter>{code}</rechtscharakter></{class}>"),
        );
        let s = d.stipulations(&d.features[0]);
        (s.legal_character.unwrap().meaning, s.binding)
    };
    assert_eq!(
        binding("BP_BauGrenze", "1000"),
        (Some("stipulation"), Some(true))
    );
    assert_eq!(
        binding("SO_Denkmalschutzrecht", "1000"),
        (Some("stipulation"), Some(true))
    );
    assert_eq!(
        binding("SO_Denkmalschutzrecht", "1500"),
        (Some("land_use_plan"), Some(false))
    );
    assert_eq!(
        binding("FP_BebauungsFlaeche", "1000"),
        (Some("land_use_plan"), Some(false))
    );
    assert_eq!(binding("RP_Achse", "1000"), (None, None));
    assert_eq!(binding("LP_Erholung", "3000"), (None, None));
}

#[test]
fn a_property_means_what_its_class_makes_of_it() {
    let limits = |class: &str, inside: &str| {
        let d = read(
            Version::V6_1,
            &format!("<{class} gml:id='a'>{inside}</{class}>"),
        );
        let s = d.stipulations(&d.features[0]);
        assert!(s.issues.is_empty() && s.uninterpreted.is_empty(), "{s:?}");
        s.limits
            .iter()
            .map(|l| (l.quantity, l.bound, l.value))
            .collect::<Vec<_>>()
    };
    let depth = "<bautiefe uom='m'>5</bautiefe>";
    assert_eq!(
        limits("BP_StrassenbegrenzungsLinie", depth),
        [(Quantity::StreetSetback, Bound::Minimum, 5.0)]
    );
    assert_eq!(
        limits("BP_BauGrenze", depth),
        [(Quantity::BuildingDepth, Bound::Maximum, 5.0)]
    );
    for class in ["BP_NebenanlagenFlaeche", "BP_GemeinschaftsanlagenFlaeche"] {
        assert_eq!(
            limits(class, "<Zmax>1</Zmax><ZUmax>2</ZUmax>"),
            [
                (Quantity::GarageStoreys, Bound::Maximum, 1.0),
                (Quantity::GarageBasementStoreys, Bound::Maximum, 2.0),
            ]
        );
    }
}

#[test]
fn nothing_said_about_a_roof_or_a_height_is_lost() {
    let s = only(
        Version::V6_1,
        "<dachgestaltung><BP_Dachgestaltung><DNmax uom='grad'>30</DNmax><dachform>3100</dachform>\
         <detaillierteDachform codeSpace='x'>31001</detaillierteDachform>\
         <hoehenangabe><XP_Hoehenangabe><hoehenbezug>2000</hoehenbezug><hMax uom='m'>9</hMax><neu>1</neu></XP_Hoehenangabe></hoehenangabe>\
         </BP_Dachgestaltung></dachgestaltung>\
         <hoehenangabe><XP_Hoehenangabe><bezugspunkt>2000</bezugspunkt><hMax uom='m'>-</hMax></XP_Hoehenangabe></hoehenangabe>\
         <hoehenangabe><XP_Hoehenangabe><h uom='m'>7</h></XP_Hoehenangabe></hoehenangabe>\
         <baugrenze xlink:href='#x'/><text>T</text><aufschrift>A</aufschrift>",
    );
    let h = &s.roofs[0].heights[0];
    assert_eq!((h.bound, h.metres), (Bound::Maximum, 9.0));
    assert!(h.point.is_none() && h.point_text.is_none());
    assert_eq!(
        s.uninterpreted,
        [
            "baugrenze",
            "dachgestaltung/detaillierteDachform",
            "dachgestaltung/hoehenangabe/neu"
        ]
    );
    let named: Vec<_> = s.issues.iter().map(|i| i.property.as_str()).collect();
    assert_eq!(named, ["hMax", "hoehenangabe"]);
    assert!(s.heights.is_empty() && s.height_ranges.is_empty());
    assert_eq!(
        (s.text.as_deref(), s.inscription.as_deref()),
        (Some("T"), Some("A"))
    );
}

#[test]
fn a_height_of_a_place_is_neither_a_limit_nor_a_range() {
    let d = read(
        Version::V6_1,
        "<BP_HoehenMass gml:id='a'><hoehenangabe><XP_Hoehenangabe><hoehenbezug>1200</hoehenbezug>\
         <h uom='m'>12.5</h></XP_Hoehenangabe></hoehenangabe></BP_HoehenMass>",
    );
    let s = d.stipulations(&d.features[0]);
    assert_eq!(s.spot_heights[0].metres, 12.5);
    assert_eq!(
        s.spot_heights[0].datum.as_ref().unwrap().meaning,
        Some("nhn_dhhn2016")
    );
    assert!(s.heights.is_empty() && s.height_ranges.is_empty() && s.issues.is_empty());
}

#[test]
fn a_plan_says_what_its_sections_say() {
    let plan = |version, plan: &str, one: &str, two: &str| {
        let d = read(
            version,
            &format!(
                "<BP_Plan gml:id='p'>{plan}<bereich xlink:href='#b'/></BP_Plan>---\
                 <BP_Bereich gml:id='b'>{one}</BP_Bereich>---\
                 <BP_Bereich gml:id='c'>{two}<gehoertZuPlan xlink:href='#p'/></BP_Bereich>---\
                 <BP_Bereich gml:id='other'><versionBauNVODatum>2000-01-01</versionBauNVODatum></BP_Bereich>"
            ),
        );
        d.plans().remove(0)
    };
    let edition = |date: &str| format!("<versionBauNVODatum>{date}</versionBauNVODatum>");
    let (old, new) = (edition("1968-11-26"), edition("1990-01-23"));
    let date = |p: &openbim_xplanung::Plan| p.baunvo.as_ref().and_then(|b| b.date.clone());
    let p = plan(Version::V5_0, "", &old, &old);
    assert_eq!(date(&p).as_deref(), Some("1968-11-26"));
    assert_eq!(p.issues, []);
    let p = plan(Version::V5_4, "", &old, &new);
    assert_eq!((date(&p), p.issues.len()), (None, 1));
    // One section says nothing: what holds there is not known.
    let p = plan(Version::V5_0, "", &old, "");
    assert_eq!((date(&p), p.issues.len()), (None, 1));
    let words = "<versionBauNVOText>von 1990</versionBauNVOText>";
    let p = plan(Version::V5_4, &format!("{words}{new}"), &new, words);
    assert_eq!(p.issues, []);
    let p = plan(Version::V5_4, &new, &old, "");
    assert_eq!(
        (date(&p).as_deref(), p.issues.len()),
        (Some("1990-01-23"), 1)
    );

    let change = "<wurdeGeaendertVonPlan><XP_VerbundenerPlan><planName>Neu</planName>\
        <aenderungsArt>3000</aenderungsArt></XP_VerbundenerPlan></wurdeGeaendertVonPlan>";
    let more = "<hoehenbezug>NN</hoehenbezug><rechtsverordnungsDatum>2019-09-02</rechtsverordnungsDatum>\
        <veraenderungssperre>true</veraenderungssperre>";
    let p = plan(Version::V6_1, &format!("{more}{change}"), change, "");
    let by: Vec<_> = p.changed_by.iter().map(|c| c.section.as_deref()).collect();
    assert_eq!(by, [None, Some("b")]);
    assert_eq!(
        p.changed_by[1].change.as_ref().unwrap().meaning,
        Some("replaced")
    );
    assert_eq!(p.height_system.as_deref(), Some("NN"));
    assert_eq!(p.ordinance.as_deref(), Some("2019-09-02"));
    assert_eq!(p.uninterpreted, ["veraenderungssperre"]);
}

#[test]
fn a_linked_plan_is_named_or_referred_to() {
    let d = read(
        Version::V6_1,
        "<BP_Plan gml:id='p'><wurdeGeaendertVonPlan><XP_VerbundenerPlan><aenderungsArt>1000</aenderungsArt>\
         <aenderungsdatum>2024-01-01</aenderungsdatum><verbundenerPlan xlink:href='#q'/><neu>1</neu></XP_VerbundenerPlan></wurdeGeaendertVonPlan>\
         <wurdeGeaendertVonPlanBereich><XP_VerbundenerPlanBereich><planName>B</planName><bereichNummer>2</bereichNummer>\
         <verbundenerPlanBereich xlink:href='#s'/></XP_VerbundenerPlanBereich></wurdeGeaendertVonPlanBereich></BP_Plan>",
    );
    let p = d.plans().remove(0);
    let [a, b] = &p.changed_by[..] else { panic!() };
    assert_eq!(
        (a.reference.as_deref(), a.date.as_deref()),
        (Some("#q"), Some("2024-01-01"))
    );
    assert_eq!(
        (
            b.other_section.as_deref(),
            b.other_section_reference.as_deref()
        ),
        (Some("2"), Some("#s"))
    );
    assert_eq!(p.uninterpreted, ["wurdeGeaendertVonPlan/neu"]);
}

#[test]
fn many_plans_are_read_in_linear_time() {
    let text: Vec<String> = (0..20_000)
        .map(|i| {
            format!(
                "<BP_Plan gml:id='p{i}'><bereich xlink:href='#b{i}'/></BP_Plan>---\
                 <BP_Bereich gml:id='b{i}'><gehoertZuPlan xlink:href='#p{i}'/></BP_Bereich>"
            )
        })
        .collect();
    let d = Document::read(document(Version::V6_1, &text.join("---")).as_bytes()).unwrap();
    let start = std::time::Instant::now();
    assert_eq!(d.plans().len(), 20_000);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

#[test]
fn a_reference_out_of_the_document_is_an_issue() {
    let s = only(
        Version::V6_1,
        "<refTextInhalt xlink:href='https://example.org/wfs?id=T1'/><abweichungText xlink:href='T2'/>\
         <gehoertZuBereich xlink:href='http://example.org/B'/><refTextInhalt xlink:href='#t'/>",
    );
    assert_eq!((s.texts, s.section), (vec!["t".to_owned()], None));
    let named: Vec<_> = s.issues.iter().map(|i| i.property.as_str()).collect();
    assert_eq!(
        named,
        ["refTextInhalt", "abweichungText", "gehoertZuBereich"]
    );
}

#[test]
fn an_area_that_cannot_be_compared_with_the_position_is_an_issue() {
    let area = |inside: &str| {
        format!("<BP_BaugebietsTeilFlaeche gml:id='ID'>{inside}</BP_BaugebietsTeilFlaeche>")
    };
    let old = AREA
        .replace(
            "gml:Polygon>",
            "gml:Polygon xmlns:gml='http://www.opengis.net/gml'>",
        )
        .replace(
            "</gml:Polygon xmlns:gml='http://www.opengis.net/gml'>",
            "</gml:Polygon>",
        );
    let other = AREA.replace("<gml:Polygon>", "<gml:Polygon srsName='EPSG:31467'>");
    let same = AREA.replace(
        "<gml:Polygon>",
        "<gml:Polygon srsName='urn:ogc:def:crs:EPSG::25832'>",
    );
    for (inside, features, issues) in [
        (same.as_str(), 1, 0),
        (other.as_str(), 0, 1),
        (old.as_str(), 0, 1),
        ("<position xlink:href='#g'/>", 0, 1),
        ("<position/>", 0, 1),
        ("<GRZ>0.4</GRZ>", 0, 0),
    ] {
        let d = read(Version::V6_1, &area(inside));
        let here = d.rules_at(5.0, 5.0, 0.002);
        assert_eq!(
            (here.features.len(), here.issues.len()),
            (features, issues),
            "{inside}"
        );
    }
    let d = read(Version::V6_1, &area(AREA));
    for (x, y, t) in [
        (f64::NAN, 5.0, 0.002),
        (5.0, f64::INFINITY, 0.002),
        (5.0, 5.0, f64::NAN),
        (5.0, 5.0, -1.0),
    ] {
        let here = d.rules_at(x, y, t);
        assert_eq!((here.features.len(), here.issues.len()), (0, 1));
    }
}

#[test]
fn an_answer_that_is_not_complete_is_refused() {
    let answer = |attributes: &str, more: &str| {
        Document::read(
            format!(
                "<wfs:FeatureCollection xmlns:wfs='http://www.opengis.net/wfs/2.0' xmlns:gml='http://www.opengis.net/gml/3.2' {attributes}>\
                 <wfs:member><BP_Plan xmlns='http://www.xplanung.de/xplangml/6/1' gml:id='a'/></wfs:member>{more}</wfs:FeatureCollection>"
            )
            .as_bytes(),
        )
    };
    assert!(answer("numberMatched='1' numberReturned='1'", "").is_ok());
    assert!(answer("numberMatched='unknown' numberReturned='1'", "").is_ok());
    for (attributes, more) in [
        ("numberMatched='100' numberReturned='1'", ""),
        (
            "numberMatched='unknown' numberReturned='1'",
            "<wfs:truncatedResponse/>",
        ),
    ] {
        assert!(matches!(
            answer(attributes, more),
            Err(Error::Incomplete { .. })
        ));
    }
    let again = |name: &str| {
        let more = format!(
            "<wfs:member><BP_Plan xmlns='http://www.xplanung.de/xplangml/6/1' gml:id='a'>{name}</BP_Plan></wfs:member>"
        );
        answer("", &more)
    };
    assert_eq!(again("").unwrap().features.len(), 1);
    assert!(matches!(
        again("<name>B</name>"),
        Err(Error::RepeatedId { .. })
    ));
}

/// Cuts and flips bytes of a document: every outcome is allowed but a panic.
#[test]
fn damaged_input_never_panics() {
    let good = document(
        Version::V6_1,
        &format!(
            "<BP_BaugebietsTeilFlaeche gml:id='a'>{AREA}<GRZ>0.4</GRZ></BP_BaugebietsTeilFlaeche>"
        ),
    )
    .into_bytes();
    let mut seed = 7_u32;
    let mut next = |n: usize| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as usize % n
    };
    for i in 0..4000 {
        let mut b = good.clone();
        if i % 2 == 0 {
            b.truncate(next(good.len()));
        }
        for _ in 0..next(4) {
            let at = next(b.len().max(1)).min(b.len().saturating_sub(1));
            if let Some(byte) = b.get_mut(at) {
                *byte = [b'<', b'>', b'0', b' ', b'9', b'e', b'-', 0xff][next(8)];
            }
        }
        if let Ok(d) = Document::read(&b) {
            for f in &d.features {
                let _ = (
                    d.geometry(f).map(|g| g.map(|g| g.area())),
                    d.stipulations(f),
                );
            }
            let _ = (d.at(1.0, 1.0, 0.01), d.plans(), d.write());
        }
    }
}
