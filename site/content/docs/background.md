+++
title = "XWasser and SHAPTH"
description = "What XWasser and SHAPTH are, who has to send drinking-water test reports, since when each German state requires it, and what is in the file."
weight = 15

[extra]
seo_title = "What are XWasser and SHAPTH? Duties, dates and terms"
+++

**XWasser** is the German standard for exchanging drinking-water data between laboratories, water suppliers and health
offices, as XML. It belongs to the XÖV family of public-sector standards and is published by the Bavarian LGL.
**SHAPTH** (*Schnittstellenharmonisierung und Austauschplattform Trinkwasserhygiene*) is the platform of the German states
that carries these messages.

## How a report travels

1. The operator of a water supply (*Betreiber*) has the water tested by an approved laboratory
   (*zugelassene Untersuchungsstelle*).
2. The laboratory records the results. Its software writes them as an XWasser message, or somebody types them into the web
   form of SHAPTH.
3. SHAPTH checks the message and rejects it if it breaks the standard or certain Business Rules.
4. The health office (*Gesundheitsamt*) receives the report.

For most tests, the operator owes the health office a copy of the results within two weeks, and the states can prescribe the
electronic form ([§ 44 (2) TrinkwV](https://www.gesetze-im-internet.de/trinkwv_2023/__44.html)). A result over a limit
cannot wait for that: the operator must report it at once
([§ 47](https://www.gesetze-im-internet.de/trinkwv_2023/__47.html)).

`xwasser` works before step 3. It reads the file on your computer and says what SHAPTH would reject and what the law asks for.

## Since when it is mandatory

Each state decides by a general order (*Allgemeinverfügung*). As of 18 December 2026:

| From | States |
|---|---|
| 1 January 2027 | Baden-Württemberg, Brandenburg, Bremen, Hamburg, Mecklenburg-Vorpommern, Lower Saxony, North Rhine-Westphalia, Saxony |
| 1 July 2027 | Bavaria, Berlin, Schleswig-Holstein |
| In preparation | Hesse, Saarland, Saxony-Anhalt, Thuringia |
| Not announced | Rhineland-Palatinate |

Some states accept the old way for a transition period. The order of your state decides;
[SHAPTH lists them all](https://shapth.info/allgemeinverfuegungen).

## What is in a report

XWasser has messages for test reports, sampling plans and yearly reports. `xwasser` handles the message
`vorgang.transportieren.2010` with a test report (*Prüfbericht*):

```text
vorgang.transportieren.2010
├── nachrichtenkopf.g2g               sender, receiver, time, UUID
└── vorgang
    └── pruefbericht                  title, version, laboratory, overall rating
        ├── probennahmestelle         sampling point, such as a tap
        └── probe                     sample: time, kind of water
            └── analyseergebnisParameter
                                      result: parameter, value, unit, rating
```

Most fields hold a code from a list. Lead is `15015` in the list of parameters, mg/l is `1310` in the list of units.

There are two versions, **1.0.0** and **1.0.1**, with different namespaces and a different order at the top of the message.
The file says which one it is, and `xwasser` reads and writes both.

## Terms

| Term | Meaning |
|---|---|
| TrinkwV | *Trinkwasserverordnung*, the [drinking water ordinance](https://www.gesetze-im-internet.de/trinkwv_2023/) of 2023, with the limits |
| Business Rules | What SHAPTH checks beyond the schema, for example that an exceeded limit is explained |
| XÖV | The framework for data standards of the German public administration |
| LIMS | The software of a laboratory |
| DIN 91379 | The characters allowed in names and texts of the administration |
| Genericode | The XML format of the code lists |
| TEIS, Octoware | Older systems whose parameter codes XWasser replaces |

## Official sources

- [Standard, schemas and Business Rules](https://www.xrepository.de/details/urn:xoev-de:lgl:standard:xwasser) in the
  XRepository
- [SHAPTH](https://shapth.info) and its [developer guide](https://shapth.info/docs)
- [TrinkwV](https://www.gesetze-im-internet.de/trinkwv_2023/), the text of the ordinance

`xwasser` is independent of all of them.
