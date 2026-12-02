# Heredis file format

What is known of the Heredis format, for the future Heredis import (decisions in `CLAUDE.md`, "Heredis import research"). Heredis publishes no specification: everything below was observed in two files, and anything inferred is marked as such.

| Schema | Heredis | File studied |
| --- | --- | --- |
| 713 | PC 20.2 | the user's tree, read through a report of its structure and codes (no personal data): 2,326 persons, 743 unions, 3,242 events, 313 places, 527 sources, 504 notes, 811 media. Created as schema 625 in 2020, upgraded 625 → 709 → 713. |
| 2703 | PC 27.1 | a three-person sample (a person and their parents) made for this study. |

The import supports schema 713 only. Figures below come from the 713 file unless stated otherwise.

## Files

- A tree is a folder `<name>.hmw` holding `<name>.heredis`, `<name>.heredis.bak` (the previous save) and a `Media` folder (seen with 27.1). A `.hmwsav` file is understood to be an archive of the same files; its layout has not been checked yet.
- A `.heredis` file is a plain SQLite 3 database: UTF-8, rollback journal, `user_version` and `application_id` both 0, 60 to 70 tables with French names. Triggers keep counters and sort keys up to date in plain SQL: no custom SQL functions or collations, so any SQLite library can read the file. The two FTS4 tables (`IndividusFullText`, `NotesFullText`) only serve Heredis' search.
- Version: `Informations` rows `DatabaseVersion` and `VersionText` (`HEREDIS_PC 20.2`), and `Preferences.DatabaseVersion`. `DatabaseUpgradeLog` lists the upgrades (`VersionFrom`, `VersionTo`, `Status`).
- Conventions: `CodeID` is the primary key of every record table and `Xref…` columns reference it; `…UCD` columns are uppercase copies without accents and `…Tri` columns sort keys, both derived; `DateCreation` and `DateModification` are `YYYY-MM-DD HH:MM:SS` text (UTC in the 27.1 sample). The `Informations` row `LocalisationEvent` is the language of the event type names (`fr`); in 27.1, `Particules` lists the surname particles (`de `, `d'`...).

## Persons: `Individus`

- `Sexe` is a character code: 109 (`m`) male, 102 (`f`) female, 63 (`?`) unknown.
- Parents: `XrefPere` and `XrefMere`, with `XrefUnionParents` the parents' union. In the 713 file `XrefPere` is always a man, `XrefMere` always a woman, and both always equal the partners of `XrefUnionParents`. A person has at most one set of parents in schema 713 (27.1 adds `LiensIndividuParents`: several parent unions, adoptive ones included).
- Last name: `XrefNom` (never null) → `Noms.Nom`, one per person in schema 713 (27.1 has `Individus.Noms` and `LiensIndividuNom`, several ordered names).
- First names: `Prenoms` as displayed, separated by spaces; regnal numbers are stored as first names ("1er", "IX"). Each first name is also a `Prenoms` record linked by `LiensPrenoms` (`Usuel` marks the usual one).
- `Surnom`: nicknames, several separated by commas. `Titre`: titles of nobility as free text (344 persons, up to 289 characters). `Prefixe`, `Suffixe`: rare.
- `Profession`: the professions as displayed (also `Professions` records linked by `LiensProfessionsIndi`).
- `XrefNote` → `Notes`.
- `XrefMainEventNaissance` and `XrefMainEventDeces`: the event shown as birth or death. When the birth or death is unknown it can be the baptism (type 8, 80 persons) or the burial (type 6, 29 persons).
- Flags with no geneiced equivalent: `SansPosterite`, `SansAlliance`, `Signature` (0–2), `Filiation` (1, 2, 4, 8), `PereIntrouvable`, `MereIntrouvable`, `FicheCoherente`, `Confidentiel`, `Marque`, `Secondaire`.
- `AlternateNames` (53 rows): other names of a person (`XrefNom`, `Prenoms`, `Surnom`...; first names linked by `LiensAlternateNamesPrenoms`). `Type`, inferred: 4 a married name (its one name is a woman's partner's last name); 0 another form of the name (49 names, often the person's own last name with other first names, or another spelling); 5 unclear (3 names). These fit the order of GEDCOM's name types (aka, birth, immigrant, maiden, married, user-defined), which is a guess.

## Root person and Sosa numbers

- `Informations.Num1Sosa` is the root person's `CodeID` (the "de cujus").
- `NumerosSosa`: one row per ancestor of the root (`XrefDeCujus`): `Generation` (the root is 1), `SosaNumStr` and `FirstSosaNumStr` (their difference is unknown), `Multiple` for an ancestor reached through several lines. 843 rows over 49 generations, the same persons as those reached through `XrefPere` and `XrefMere`.
- Only 843 of the 2,326 persons are ancestors of the root; the others are 637 other blood relatives, 213 partners of these and 633 unrelated persons (511 with no parent, child or partner).

## Unions: `Unions`

- `XrefEpoux` and `XrefEpouse`, either of which may be null (86 unions have no second partner, 6 no first; in 3 unions the first partner is a woman). `TypeUnion` 0 (`MARIAGE`, 742) or 4 (`AUTRE UNION OFFICIELLE`, 1), its label in `TypeUnionUCD`. `XrefMainEventMariage`, `XrefNote`.
- `IndividusUnions` lists the unions of each person; a person has up to 5 unions, and 171 unions have no child. `OrdreUnions` and `OrdreEnfants` (orders) are empty.

## Events: `Evenements`

- Owned by a person (`XrefIndividuProprio`) or a union (`XrefUnionProprio`), never both. `EventType` is a code, `TriTypeUCD` its name in uppercase without accents, `Titre` an optional title; for type 15 the title names the event.
- A person has at most one event of types 4, 8 and 12; other types repeat (up to 9 residences).

| Code | `TriTypeUCD` | Owner | Events |
| --- | --- | --- | --- |
| 4 | NAISSANCE | person | 952 |
| 5 | BENEDICTION | person | 3 |
| 6 | INHUMATION | person | 131 |
| 7 | RECENSEMENT | person (21 shared) | 24 |
| 8 | BAPTEME | person | 212 |
| 12 | DECES | person | 887 |
| 13 | EMIGRATION | person | 1 |
| 15 | EVENEMENT | person | 17 |
| 17 | IMMIGRATION | person | 1 |
| 18 | NATURALISATION | person | 1 |
| 19 | ORDINATION | person | 3 |
| 25 | DECORATION | person | 4 |
| 27 | SERVICE MILITAIRE | person | 28 |
| 30 | DOMICILE | person (78 shared) | 452 |
| 31 | TESTAMENT | person | 67 |
| 33 | TITRE | person | 21 |
| 38 | EVENEMENT APRES DECES | person | 1 |
| 58 | BANS | union | 17 |
| 59 | CONTRAT DE MARIAGE | union | 35 |
| 60 | CERTIFICAT DE PUBLICATION DES BANS | union | 1 |
| 61 | MARIAGE | union | 116 |
| 65 | SEPARATION | union | 3 |
| 67 | ANNULATION DU MARIAGE | union | 1 |
| 68 | MARIAGE RELIGIEUX | union | 246 |
| 87 | DESCRIPTION PHYSIQUE | person | 7 |
| 88 | INSTRUCTION | person | 7 |
| 92 | NATIONALITE | person | 4 |

- The main marriage of a union (`XrefMainEventMariage`) is a civil marriage (61), a religious marriage (68) or a marriage contract (59).
- Other fields: `DateGed` and `TimeGed` (`HH:MM`, 255 events), `XrefLieu` → `Lieux`, `XrefSubdivision` → `Subdivisions` (a precise place such as a church or a street, sometimes with coordinates), `Cause` (free text, often an act number), `AgeSurActe`, `AgeLui`, `AgeElle` (ages written on the record), `XrefNote`, `Private`, `RechercheActe`. `DateTri` is a sort key; its values appear to be Julian day numbers times 1440 (minutes), and the `Age…Tri` columns minutes.
- `Shared`: an event of one owner that other persons share (census, residence), listed in `LienIndividuEvenement`.
- `LienIndividuEvenement` (1,149 rows) links persons to an event: `XrefIndividuOrig`, `TypeLienIndividu` (the role), `Commentaire` (366 set), `Age` (262 set), `Titre`. 99 links point to the event's own person (codes 114, 120, 123 and 124), as many as there are shared events: apparently Heredis lists the owner among those sharing the event.
- `LienIndividuIndividu` (26 rows): links between two persons, `TypeLienIndividu` 3, 4, 6, 8, 9 or 15 (meanings unknown), with a comment. Type 8 (20 links) is mostly between unrelated persons of either sex, sometimes siblings; the others have one or two links each.

Heredis names no role in the file. The roles below are inferred from where each code appears and from the sex of the linked persons and their family relation to the event's person (to either partner for a union event):

| Code | Role (inferred) | Links | Where, and who |
| --- | --- | --- | --- |
| 101 | déclarant | 154 | deaths, births, burials; men, often a child or a parent of the person |
| 102 | officier de l'état civil | 47 | births, deaths, civil marriages; men, never related |
| 103 | officiant (the priest) | 80 | baptisms, religious marriages, burials; men, never related |
| 104 | parrain or marraine, by sex | 224 | baptisms (219); as many women as men, sometimes grandparents, uncles or aunts |
| 105 | a relative present at the act (medium confidence) | 127 | marriages, baptisms, deaths; three quarters are parents of the person |
| 106 | témoin | 213 | every kind of event; men, mostly unrelated |
| 107 | other member of the household, the relationship in `Titre` ("Neveu"...) | 5 | census (shared) |
| 108 | notaire | 8 | marriage contracts; unrelated |
| 110 | unknown | 4 | marriages and a death; relatives |
| 114 | person sharing the event | 166 | residences and census (shared); the person themselves or their partner |
| 120 | head of household | 21 | census (shared), one each; men, usually the event's own person |
| 121 | father | 4 | religious marriages, a birth; men, parents |
| 122 | mother | 4 | religious marriages; women, parents |
| 123 | wife of the head of household | 18 | census (shared), one each; women, mostly the partner |
| 124 | child of the head of household | 74 | census (shared); children of the person |

## Dates

`DateGed` (and `Medias.DateGed`, `Sources.DateGED`) holds GEDCOM 5.5.1 date text. Every dated event has one: no event has a sort key without it. Forms seen:

- `14 NOV 1850`, `NOV 1850`, `1850`; years of three digits (`@#DJULIAN@ 987`);
- qualifiers `ABT`, `CAL`, `BEF`, `AFT`, and ranges `BET … AND …`, combined with the forms above;
- calendar escapes: `@#DJULIAN@` (at least 860 dates: alone, after a qualifier, or on both sides of a range) and `@#DFRENCH R@` with republican months (`VEND`, `BRUM`, `VENT`, `PLUV`...) and years of one or two digits.

The file has 173 date shapes; the 113 rarest have not been seen.

## Places: `Lieux`

`Ville`, `CodeLieu` (four or five digits; INSEE or postal code, inferred), `Departement`, `Region`, `Pays`, `Latitude` and `Longitude` (2000000.0 when unknown; 308 of 313 places have coordinates), `XrefNote`. `XrefRattachementLieu` (a parent place) is never used. `Subdivisions` (287) hold the precise places: `Titre`, sometimes coordinates.

## Sources

- `Sources`: `Titre`, `Document` (the kind of document, often with years), `Cote` and `Archivage` (archive references), `Url`, `DateGED`, `TypeSource`, `NatureActe`, `Certitude` (codes, meanings unknown), `XrefRepository` → `Repositories`, `XrefNote`, `XrefNoteTranscription` (12).
- Events cite them through `LiensSourceEvenement` (one or two per event; `Citation` is always empty and the quality codes almost always 0). `LiensSourceIndividu` (citations by persons) is empty.

## Notes: `Notes`

`Note` holds the plain text of every note; `NoteRTF` the same note in RTF (485 of 504). Notes belong to events (210), sources (199), persons (38), media (37), unions (6) and places (2).

## Media

- `Medias`: `FilePath` (an absolute path for every media; none was found on the computer that read the file), `FileName`, `FileSize`, `DateGed`, `XrefNote`. Every `FileName` ends in `.jpg` but one (`.pdf`), although some `FilePath` end in `.png`.
- `MediasVignette.Vignette`: a JPEG thumbnail of every media, stored in the database (6–72 KB).
- Links, each with `Ordre` and `MediaPrincipal` (the main media): `LiensMediaIndividu` (273, 8 main), `LiensMediaEvenement` (85), `LiensMediaUnion` (7), `LiensMediaSource` (547), `LiensMediaLieu` (12).

## Not needed by an import

`Taches`, `Adresses`, `Favoris`, `BranchesMemorisees`, `DoublonsExclus`, `Redactions`, `LogsRechercheEnLigne` (online searches), `OrdreRubriquesPerso` (display order), `MediasCadres`, and the full-text tables.

## Still unknown

- The meanings of the codes above marked unknown: role 110, links between persons, alternate name type 5, source type, nature and certainty, `Filiation`; and Heredis' own names for the inferred roles (105 in particular). Heredis' list of roles, or a sample made in Heredis with one of each, would settle them.
- The 113 rarest date shapes.
- The layout of a `.hmwsav` archive, and where a schema 713 tree keeps its media files.
