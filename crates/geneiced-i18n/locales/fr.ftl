## Application

app-title = Geneiced
window-title-tree = { $tree } — Geneiced
loading-tree = Ouverture de l’arbre…
loading-library = Ouverture de la bibliothèque…
unknown = Inconnu

## Menu bar

menu-file = Fichier
menu-file-new-tree = Nouvel arbre…
menu-file-open = Ouvrir…
menu-file-open-recent = Ouvrir un arbre récent
menu-file-save = Enregistrer
menu-file-save-as = Enregistrer sous…
menu-file-export = Exporter…
menu-file-import = Importer…
menu-file-settings = Paramètres…
menu-file-quit = Quitter
menu-edit = Édition
menu-edit-undo = Annuler
menu-edit-redo = Rétablir
menu-undo-hint = Annuler (Ctrl+Z)
menu-redo-hint = Rétablir (Ctrl+Y)
menu-edit-cut = Couper
menu-edit-copy = Copier
menu-edit-paste = Coller
menu-edit-find = Rechercher
menu-edit-change-root = Changer la personne racine…
menu-tools = Outils
menu-tools-republican = Convertisseur du calendrier républicain
menu-tools-julian = Convertisseur du calendrier julien
menu-help = Aide
menu-help-check-updates = Rechercher des mises à jour
menu-help-about = À propos de Geneiced…
menu-reduce-navigation = Réduire la barre de navigation
menu-expand-navigation = Développer la barre de navigation

## Navigation bar

nav-family-tree = Arbre généalogique
nav-outside-persons = Personnes extérieures
nav-timeline = Frise chronologique
nav-statistics = Statistiques
nav-relationship = Calcul de parenté
nav-notes = Notes

## Start-up

welcome-title = Bienvenue dans Geneiced
welcome-subtitle = Commencez par créer votre premier arbre généalogique.
welcome-create-tree = Créer un nouvel arbre
welcome-open-tree = Ouvrir un arbre existant
library-error-title = La bibliothèque ne peut pas être ouverte
library-error-help = Geneiced enregistre vos arbres dans { $path }. Vérifiez que ce dossier est accessible, puis redémarrez l’application.

## Dialogs

dialog-create = Créer
dialog-open = Ouvrir
dialog-close = Fermer
new-tree-title = Nouvel arbre
new-tree-name = Nom de l’arbre
new-tree-name-placeholder = Par exemple : Ma famille
new-tree-name-required = Saisissez un nom pour l’arbre.
new-tree-root-section = Personne racine
new-tree-root-help = La personne à partir de laquelle l’arbre est construit. Toutes les autres personnes de l’arbre sont ses ancêtres.
open-tree-title = Ouvrir un arbre
open-tree-empty = La bibliothèque ne contient encore aucun arbre.
open-tree-current = Ouvert
change-root-title = Changer la personne racine
change-root-current = Personne racine actuelle : { $name }
change-root-help = La personne racine est celle à partir de laquelle l’arbre est construit : les numéros Sosa, les générations des statistiques et l’ordre des fiches à compléter partent d’elle. Choisissez la nouvelle parmi les personnes de l’arbre généalogique.
change-root-new = Nouvelle personne racine
change-root-leaving = { $count ->
    [0] Personne ne quittera l’arbre généalogique.
    [one] { $count } personne quittera l’arbre généalogique et deviendra une personne extérieure.
   *[other] { $count } personnes quitteront l’arbre généalogique et deviendront des personnes extérieures.
}
change-root-irreversible = Ce changement ne peut pas être annulé, et il vide l’historique d’annulation.
change-root-confirm = Changer
change-root-done-title = La personne racine a été changée
change-root-done = { $name } est désormais la personne racine.
change-root-left = { $count ->
    [0] Personne n’a quitté l’arbre généalogique.
    [one] { $count } personne a quitté l’arbre généalogique et est désormais une personne extérieure.
   *[other] { $count } personnes ont quitté l’arbre généalogique et sont désormais des personnes extérieures.
}
change-root-show-list = Afficher la liste
change-root-hide-list = Masquer la liste
open-tree-unavailable = Impossible à ouvrir : { $reason }

## Persons

person-first-names = Prénoms
person-first-names-placeholder = Séparés par des virgules
person-last-name = Nom (nom de naissance)
person-sex = Sexe
person-married-name = Nom d’usage
person-nicknames = Surnoms
person-nicknames-placeholder = Séparés par des virgules
person-noble = Noble
person-alive = En vie
person-title = Titre de noblesse
sex-male = H
sex-female = F
sex-unknown = Inconnu
sex-male-long = Homme
sex-female-long = Femme
sex-unknown-long = Inconnu

## Save as

save-as-title = Enregistrer sous
save-as-help = Une copie de l’arbre, avec ses photos, est enregistrée dans la bibliothèque sous un nouveau nom, puis s’ouvre. L’arbre tel qu’il est maintenant reste inchangé.
save-as-name = Nom de la copie
save-as-default-name = { $name } (copie)
save-as-name-required = Saisissez un nom pour la copie.
save-as-save = Enregistrer
save-as-busy = Enregistrement…

## Calendar converters

converter-republican = Calendrier républicain
converter-julian = Calendrier julien
converter-gregorian = Calendrier grégorien
converter-close = Fermer le convertisseur
converter-full-date = Saisissez une date complète : JJ/MM/AAAA.
converter-no-equivalent = Cette date n’a pas d’équivalent dans l’autre calendrier.
converter-outside-republican = Seules les années I à XIV (du { $start } au { $end }) peuvent être converties.
republican-month-1 = vendémiaire
republican-month-2 = brumaire
republican-month-3 = frimaire
republican-month-4 = nivôse
republican-month-5 = pluviôse
republican-month-6 = ventôse
republican-month-7 = germinal
republican-month-8 = floréal
republican-month-9 = prairial
republican-month-10 = messidor
republican-month-11 = thermidor
republican-month-12 = fructidor
republican-complementary-days = jours complémentaires
republican-year = an { $year }
republican-date = { $day ->
    [1] 1er
   *[other] { $day }
} { $month } an { $year }
republican-complementary-date = { $day ->
    [1] 1er
   *[other] { $day }e
} jour complémentaire an { $year }

## Export dialog

export-title = Exporter l’arbre
export-contents = Contenu de l’export
export-persons = Personnes
export-families = Familles
export-events = Événements
export-sources = Sources
export-pictures = Photos
export-format = Format
export-format-gedcom = GEDCOM 7 (.ged)
export-format-gedcom-help = Format standard lu par la plupart des logiciels de généalogie. Les photos ne sont pas exportées, seulement le texte.
export-format-gedzip = Archive GEDZIP (.gdz)
export-format-gedzip-help = Le fichier GEDCOM 7 et les photos de profil dans un seul fichier zip. Tous les logiciels de généalogie ne savent pas encore le lire.
export-button = Exporter…
export-busy = Export en cours…
export-dialog-title = Exporter l’arbre
export-dialog-filter-gedcom = Fichier GEDCOM 7
export-dialog-filter-gedzip = Archive GEDZIP
## Family tree page

tree-search-placeholder = Rechercher une personne…
tree-search-no-results = Aucune personne trouvée.
tree-search-more-results = Seuls les { $count } premiers résultats sont listés : précisez la recherche.
tree-search-result-birth = Naissance : { $date }
tree-generations = Générations
tree-generations-all = Toutes
tree-close-relatives = Famille proche
tree-fit = Ajuster à l’écran
tree-show-root = Personne racine
tree-show-previous = Personne précédente
tree-view-tree = Vue en arbre
tree-view-fan = Éventail
# Années de naissance et de décès dans une case de l’éventail, par exemple « 1850 – 1921 ».
fan-years = { $birth } – { $death }
tree-truncated = { $count ->
    [one] L’arbre est trop grand pour être affiché entièrement : 1 génération est affichée.
   *[other] L’arbre est trop grand pour être affiché entièrement : { $count } générations sont affichées.
}
tree-unavailable = L’arbre ne peut pas être affiché.

## Timeline page

timeline-exact-only = Seuls les événements à date exacte (jour, mois et année) sont affichés.
timeline-types = Types d’événements
timeline-filters = Filtres
timeline-types-value = { $count ->
    [0] Tous
    [one] { $count } masqué
   *[other] { $count } masqués
}
timeline-persons-value = { $count ->
    [0] Tout le monde
    [one] { $count } personne
   *[other] { $count } personnes
}
timeline-types-all = Tout afficher
timeline-types-none = Tout masquer
timeline-fit = Ajuster à l’écran
timeline-empty = Aucun événement n’a encore de date exacte.
timeline-empty-filtered = Aucun événement des types choisis n’a de date exacte.
timeline-chip = { $event } · { $names }
timeline-couple = { $first } et { $second }
timeline-include-outside = Inclure les personnes extérieures
timeline-group = { $first } et { $count } autres
timeline-card-help = Cliquez sur un nom pour afficher la personne dans l’arbre.
timeline-persons = Personnes
timeline-persons-help = N’afficher que les événements de certaines personnes.
timeline-persons-chosen = Seuls les événements de ces personnes sont affichés.
timeline-remove-person = Retirer du filtre
timeline-related-events = Tous les événements liés
timeline-related-events-help = Aussi les événements où elles figurent parmi les autres personnes (témoins, parrains…).
timeline-show-everyone = Afficher tout le monde
timeline-empty-persons = Aucun événement des personnes et des types choisis n’a de date exacte.

## Statistics page

stats-overview = Vue d’ensemble
stats-tile-persons = { $count ->
    [one] personne
   *[other] personnes
}
stats-tile-generations = { $count ->
    [one] génération d’ancêtres
   *[other] générations d’ancêtres
}
stats-tile-events = { $count ->
    [one] événement
   *[other] événements
}
stats-tile-places = { $count ->
    [one] lieu
   *[other] lieux
}
stats-tile-lifespan = durée de vie moyenne
stats-tile-outside = { $count ->
    [one] personne extérieure, non comptée
   *[other] personnes extérieures, non comptées
}
stats-tile-birth-dates = avec une date de naissance
stats-tile-complete = { $count ->
    [one] fiche complète
   *[other] fiches complètes
}
stats-men = Hommes
stats-women = Femmes
stats-unknown-sex = Sexe inconnu
stats-everyone = Tous
stats-events-by-type = Événements par type
stats-custom-types = Types d’événements personnalisés
stats-places = Lieux
stats-earliest-date = Date la plus ancienne
stats-latest-date = Date la plus récente
stats-quality = Qualité des données
stats-with-birth-date = Avec une date de naissance
stats-with-death-date = Avec une date de décès
stats-alive = En vie
stats-with-place = Avec un lieu
stats-with-source = Avec une source
stats-with-warnings = Avec des alertes sur les données
stats-suspected-duplicates = Doublons possibles
stats-incomplete = Fiches incomplètes
stats-incomplete-help = Une fiche est incomplète sans prénoms, nom, sexe, date de naissance, date de décès (sauf si la case « En vie » de la personne est cochée) ou date de l’un de ses mariages.
stats-incomplete-help-strict = La complétion stricte est activée : une fiche est incomplète sans prénoms, nom, sexe, date de naissance exacte, date de décès exacte (sauf si la case « En vie » de la personne est cochée) ou date exacte de l’un de ses mariages. Une date exacte a un jour, un mois et une année.
stats-incomplete-total = Fiches incomplètes
stats-missing-first-names = Sans prénoms
stats-missing-last-name = Sans nom
stats-missing-sex = Sexe inconnu
stats-missing-birth-date = Sans date de naissance
stats-missing-death-date = Sans date de décès ni « En vie »
stats-missing-marriage-date = Avec un mariage non daté
stats-missing-birth-date-exact = Sans date de naissance exacte
stats-missing-death-date-exact = Sans date de décès exacte ni « En vie »
stats-missing-marriage-date-exact = Avec un mariage sans date exacte
stats-incomplete-list = Fiches à compléter
stats-incomplete-list-help = Les plus proches de la personne racine d’abord. Cliquez sur un nom pour afficher la personne dans l’arbre.
stats-incomplete-none = Toutes les fiches sont complètes.
stats-incomplete-count = { $count ->
    [one] { $value } fiche à compléter
   *[other] { $value } fiches à compléter
}
stats-incomplete-show = Afficher la liste
stats-incomplete-hide = Masquer la liste
stats-missing = Manque : { $items }
stats-item-first-names = prénoms
stats-item-last-name = nom
stats-item-sex = sexe
stats-item-birth-date = date de naissance
stats-item-death-date = date de décès
stats-item-marriage-date = date de mariage
stats-item-birth-date-exact = date de naissance exacte
stats-item-death-date-exact = date de décès exacte
stats-item-marriage-date-exact = date de mariage exacte
stats-incomplete-shown = { $shown } sur { $total } affichées
stats-incomplete-more = { $count ->
    [one] En afficher 1 de plus
   *[other] En afficher { $value } de plus
}
stats-generations = Ancêtres par génération
stats-generation = Génération
stats-known = Connus / possibles
stats-completeness = Complétude
stats-distinct = Personnes distinctes
stats-collapse = Implexe
stats-generations-help = La génération 1 regroupe les parents de la personne racine. Un ancêtre atteint par plusieurs lignées occupe plusieurs places.
# $ancestors est le nombre mis en forme, $count le même nombre pour les pluriels.
stats-distinct-ancestors = { $count ->
    [one] { $ancestors } ancêtre distinct
   *[other] { $ancestors } ancêtres distincts
}
stats-generations-collapse = Implexe sur les générations listées : { $value }
stats-generations-more = { $count ->
    [one] 1 génération plus ancienne n’est pas listée.
   *[other] { $count } générations plus anciennes ne sont pas listées.
}
stats-no-ancestors = La personne racine n’a pas encore de parent connu.
stats-life = Âges
stats-life-help = Les âges utilisent les dates connues au moins à l’année près. Le premier enfant est l’enfant né le premier parmi ceux présents dans l’arbre.
stats-lifespan = Durée de vie
stats-first-child = Âge au premier enfant
stats-first-marriage = Âge au premier mariage
stats-by-century = Par siècle de naissance
stats-century = { $start }–{ $end }
stats-longest-lives = Vies les plus longues
stats-no-life-figures = Aucun âge ne peut encore être calculé : il faut des dates connues au moins à l’année près.
# Un âge moyen ; $value est le nombre mis en forme.
stats-years = { $value } ans
stats-age = { $count ->
    [one] { $count } an
   *[other] { $count } ans
}
# $value est le nombre mis en forme, $count le même nombre pour les pluriels.
stats-sample = { $count ->
    [one] 1 personne
   *[other] { $value } personnes
}
stats-no-value = —
stats-rankings = Noms, lieux et professions
stats-last-names = Noms de famille
stats-first-names = Prénoms
stats-birth-places = Lieux de naissance
stats-death-places = Lieux de décès
stats-professions = Professions
stats-ranking-empty = Aucun pour l’instant.
stats-percent = { $value } %
stats-percent-below = < { $value } %
stats-ratio = { $known } / { $possible }
stats-dates = { $birth } – { $death }

## Relationship calculator page

kinship-first = Première personne
kinship-second = Seconde personne
kinship-swap = Inverser
kinship-choose = Choisissez deux personnes de l’arbre pour voir leur lien de parenté.
kinship-same-person = Il s’agit de la même personne.
# $relation est un nom de parenté, comme « grand-oncle ». $vowel vaut yes
# quand il commence par une voyelle, $elision quand $first commence par une
# voyelle ou un h.
kinship-relation = { $second } est { $vowel ->
    [yes] l’{ $relation }
   *[no] { $sex ->
        [female] la { $relation }
       *[other] le { $relation }
    }
} { $elision ->
    [yes] d’{ $first }
   *[no] de { $first }
}.
kinship-no-blood = Ils n’ont aucun lien de sang.
kinship-unrelated = { $first } et { $second } n’ont aucun lien de parenté.
kinship-unknown = Aucun lien de parenté n’est connu entre { $first } et { $second }.
kinship-common-descendant = Plus proche descendant commun : { $name }
kinship-common-ancestors = { $count ->
    [one] Ancêtre commun : { $names }
   *[other] Ancêtres communs : { $names }
}
kinship-couple = { $first } et { $second }
kinship-ties = { $count ->
    [one] Ils sont apparentés d’une seule façon.
   *[other] Ils sont apparentés de { $count } façons, la plus proche d’abord.
}
kinship-omitted = { $count ->
    [one] Un lien plus éloigné n’est pas listé.
   *[other] { $count } liens plus éloignés ne sont pas listés.
}
kinship-chain-help = Cliquez sur une personne pour l’afficher dans l’arbre.

## Relationship names. $sex is male, female or other (unknown).

kin-ancestor = { $generations ->
    [1] { $sex ->
        [male] père
        [female] mère
       *[other] parent
    }
    [2] { $sex ->
        [male] grand-père
        [female] grand-mère
       *[other] grand-parent
    }
    [3] { $sex ->
        [male] arrière-grand-père
        [female] arrière-grand-mère
       *[other] arrière-grand-parent
    }
    [4] { $sex ->
        [male] arrière-arrière-grand-père
        [female] arrière-arrière-grand-mère
       *[other] arrière-arrière-grand-parent
    }
   *[other] { $sex ->
        [male] grand-père
        [female] grand-mère
       *[other] grand-parent
    } à la { $generations }e génération
}
kin-descendant = { $generations ->
    [1] { $sex ->
        [male] fils
        [female] fille
       *[other] enfant
    }
    [2] { $sex ->
        [male] petit-fils
        [female] petite-fille
       *[other] petit-enfant
    }
    [3] { $sex ->
        [male] arrière-petit-fils
        [female] arrière-petite-fille
       *[other] arrière-petit-enfant
    }
    [4] { $sex ->
        [male] arrière-arrière-petit-fils
        [female] arrière-arrière-petite-fille
       *[other] arrière-arrière-petit-enfant
    }
   *[other] { $sex ->
        [male] petit-fils
        [female] petite-fille
       *[other] petit-enfant
    } à la { $generations }e génération
}
kin-sibling = { $sex ->
    [male] frère
    [female] sœur
   *[other] frère ou sœur
}
# Un lien par un seul ancêtre commun, comme un demi-frère.
kin-half = demi-{ $relation }
kin-uncle = { $generations ->
    [1] { $sex ->
        [male] oncle
        [female] tante
       *[other] oncle ou tante
    }
    [2] { $sex ->
        [male] grand-oncle
        [female] grand-tante
       *[other] grand-oncle ou grand-tante
    }
    [3] { $sex ->
        [male] arrière-grand-oncle
        [female] arrière-grand-tante
       *[other] arrière-grand-oncle ou arrière-grand-tante
    }
    [4] { $sex ->
        [male] arrière-arrière-grand-oncle
        [female] arrière-arrière-grand-tante
       *[other] arrière-arrière-grand-oncle ou arrière-arrière-grand-tante
    }
   *[other] { $sex ->
        [male] grand-oncle
        [female] grand-tante
       *[other] grand-oncle ou grand-tante
    } à la { $generations }e génération
}
kin-nephew = { $generations ->
    [1] { $sex ->
        [male] neveu
        [female] nièce
       *[other] neveu ou nièce
    }
    [2] { $sex ->
        [male] petit-neveu
        [female] petite-nièce
       *[other] petit-neveu ou petite-nièce
    }
    [3] { $sex ->
        [male] arrière-petit-neveu
        [female] arrière-petite-nièce
       *[other] arrière-petit-neveu ou arrière-petite-nièce
    }
    [4] { $sex ->
        [male] arrière-arrière-petit-neveu
        [female] arrière-arrière-petite-nièce
       *[other] arrière-arrière-petit-neveu ou arrière-arrière-petite-nièce
    }
   *[other] { $sex ->
        [male] petit-neveu
        [female] petite-nièce
       *[other] petit-neveu ou petite-nièce
    } à la { $generations }e génération
}
kin-cousin = { $degree ->
    [1] { $sex ->
        [male] cousin germain
        [female] cousine germaine
       *[other] cousin germain ou cousine germaine
    }
    [2] { $sex ->
        [male] cousin issu de germain
        [female] cousine issue de germain
       *[other] cousin issu de germain ou cousine issue de germain
    }
   *[other] { $sex ->
        [male] cousin
        [female] cousine
       *[other] cousin ou cousine
    } au { $degree }e degré
}
# Un cousin d’une autre génération : $relation est le nom du cousin, $older
# vaut yes quand le cousin appartient à la génération la plus ancienne.
kin-removed = { $degree ->
    [1] { $removed ->
        [1] { $older ->
            [yes] { $sex ->
                [male] oncle à la mode de Bretagne
                [female] tante à la mode de Bretagne
               *[other] oncle ou tante à la mode de Bretagne
            }
           *[no] { $sex ->
                [male] neveu à la mode de Bretagne
                [female] nièce à la mode de Bretagne
               *[other] neveu ou nièce à la mode de Bretagne
            }
        }
       *[other] { $relation }, à { $removed } générations d’écart
    }
   *[other] { $removed ->
        [1] { $relation }, à 1 génération d’écart
       *[other] { $relation }, à { $removed } générations d’écart
    }
}
kin-partner = { $married ->
    [yes] { $sex ->
        [male] mari
        [female] épouse
       *[other] époux ou épouse
    }
   *[no] { $sex ->
        [male] conjoint
        [female] conjointe
       *[other] conjoint ou conjointe
    }
}
kin-parent-in-law = { $generations ->
    [1] { $sex ->
        [male] beau-père
        [female] belle-mère
       *[other] beau-parent
    }
   *[other] { $ancestor } par alliance
}
kin-child-in-law = { $generations ->
    [1] { $sex ->
        [male] gendre
        [female] belle-fille
       *[other] gendre ou belle-fille
    }
   *[other] { $descendant } par alliance
}
kin-sibling-in-law = { $sex ->
    [male] beau-frère
    [female] belle-sœur
   *[other] beau-frère ou belle-sœur
}
kin-step-parent = { $generations ->
    [1] { $sex ->
        [male] beau-père
        [female] belle-mère
       *[other] beau-parent
    }
   *[other] { $ancestor } par alliance
}
kin-step-child = { $generations ->
    [1] { $sex ->
        [male] beau-fils
        [female] belle-fille
       *[other] beau-fils ou belle-fille
    }
   *[other] { $descendant } par alliance
}

## Notes page

notes-new = Nouvelle note
notes-empty = Aucune note pour l’instant. Notez ici vos pistes, les actes à chercher et ce qu’il reste à faire.
notes-none-tagged = Aucune note n’a les étiquettes choisies.
notes-tags = Étiquettes
notes-no-tags = Aucune étiquette : donnez sa première à une note.
notes-created = Créée le { $date }
notes-empty-note = Note vide
notes-delete = Supprimer la note
# $name is the name of the tag.
notes-delete-tag = Supprimer l’étiquette « { $name } » de toutes les notes
notes-filter-placeholder = Filtrer par étiquette
notes-no-matching-tag = Aucune étiquette ne correspond.
notes-unselect-tag = Retirer du filtre
note-title = Note
note-placeholder = Écrivez en Markdown : # titre, **gras**, *italique*, - liste, `code`, [lien](adresse)
note-add-tag = Ajouter une étiquette
note-create-tag = Créer l’étiquette « { $name } »
note-remove-tag = Retirer l’étiquette
notify-note-deleted = La note a été supprimée.
notify-tag-deleted = L’étiquette « { $name } » a été supprimée.

## Summary and full cards

card-sosa = Sosa { $number }
card-birth = ° { $date }
card-death = † { $date }
card-alive = en vie
full-card-professions = Professions
full-card-professions-placeholder = Séparées par des virgules
full-card-parents = Parents
full-card-replace = Remplacer
full-card-replace-parent = Remplacer ce parent, pour cette personne seulement
full-card-remove-parent = Retirer ce parent, pour cette personne seulement
full-card-partners = { $count ->
    [one] Conjoint
   *[other] Conjoints
}
full-card-siblings = { $count ->
    [one] Frère ou sœur
   *[other] Frères et sœurs
}
full-card-half-siblings = { $count ->
    [one] Demi-frère ou demi-sœur
   *[other] Demi-frères et demi-sœurs
}
full-card-children = { $count ->
    [one] Enfant
   *[other] Enfants
}
full-card-notes = Notes
full-card-notes-placeholder = Notes sur cette personne
full-card-warnings = Alertes sur les données
full-card-duplicates = Doublons possibles
warning-death-before-birth = Le décès est daté avant la naissance.
warning-alive-too-old = La case « En vie » est cochée, mais la personne a plus de 120 ans.
warning-event-before-birth = L’événement « { $event } » est daté avant la naissance.
warning-event-after-death = L’événement « { $event } » est daté de plus d’un mois après le décès.
warning-duplicate-event = L’événement « { $event } » est saisi { $count ->
        [2] deux fois
       *[other] { $count } fois
    }.
warning-born-after-child = Né(e) après son enfant { $name }.
warning-parent-born-after = Son parent { $name } est né(e) après cette personne.
warning-too-young-at-birth = Avait moins de { $age } ans à la naissance de son enfant { $name }.
warning-too-old-at-birth = Avait plus de { $age } ans à la naissance de son enfant { $name }.
warning-parent-too-young = Son parent { $name } avait moins de { $age } ans à sa naissance.
warning-parent-too-old = Son parent { $name } avait plus de { $age } ans à sa naissance.
warning-died-before-child = Mort(e) plus d’un an avant la naissance de son enfant { $name }.
warning-import-date-not-understood = La date de « { $event } » n’a pas pu être lue à l’import : { $original }
warning-import-julian-converted = La date de « { $event } » a été convertie depuis le calendrier julien à l’import : { $original }
warning-import-julian-kept = La date de « { $event } » est dans le calendrier julien et a été gardée telle quelle, elle peut donc être décalée de quelques jours : { $original }
warning-import-republican-converted = La date de « { $event } » a été convertie depuis le calendrier républicain à l’import : { $original }
warning-import-qualifier-changed = La date de « { $event } » a été remplacée à l’import par le type de date le plus proche : { $original }
warning-import-picture-thumbnail = La photo n’a pas été trouvée à l’import, sa petite copie gardée dans le fichier importé est donc utilisée : { $original }
warning-import-picture-not-imported = La photo n’a pas pu être importée : { $original }
warning-parent-died-before = Son parent { $name } est mort(e) plus d’un an avant sa naissance.
event-birth = Naissance
event-baptism = Baptême
event-marriage = Mariage
event-death = Décès
event-marriage-civil = Mariage civil
event-marriage-religious = Mariage religieux

## Editing

menu-add-parent = Ajouter un parent
menu-add-child = Ajouter un enfant
menu-add-outside-person = Ajouter une personne extérieure
menu-delete = Supprimer
date-mode-exact = Exacte
date-mode-about = Vers
date-mode-before = Avant
date-mode-after = Après
date-mode-between = Entre
date-mode-and = et
date-input-placeholder = JJ/MM/AAAA
date-input-format = Saisissez la date sous la forme JJ/MM/AAAA, MM/AAAA ou AAAA.
date-input-year = L’année doit être comprise entre 1 et 9999.
date-input-month = Ce mois n’existe pas.
date-input-day = Ce jour n’existe pas dans ce mois.
date-input-missing-bound = Saisissez les deux dates de l’intervalle.
date-input-inverted = La première date de l’intervalle doit précéder la seconde.
event-field-date = Date
event-field-place = Lieu
event-field-description = Description
event-field-source = Source
event-field-partner = Avec
event-field-persons = Autres personnes
event-add-person = + Ajouter une personne
event-person-search-placeholder = Rechercher une personne…
event-remove-person = Retirer de l’événement
event-field-linked = Partagé avec
event-link-person = Lier : partager l’événement avec cette personne
event-unlink-person = Délier : remettre cette personne parmi les autres personnes
event-source-placeholder = D’où vient cette information
event-type-other = Autre…
event-type-name-placeholder = Nom du nouveau type, puis Entrée
event-remove = Supprimer
event-duplicate = Saisi { $count ->
        [2] deux fois
       *[other] { $count } fois
    }, avec le même type, la même date et les mêmes personnes.
event-duplicate-delete = Supprimer
event-duplicate-delete-help = Supprime cette copie.
event-duplicate-merge = Fusionner
event-duplicate-merge-help = Garde cette copie et y ajoute les informations des autres.
event-field-ceremony = Cérémonie
ceremony-unknown = Non précisée
ceremony-civil = Civile
ceremony-religious = Religieuse
event-choose-partner = + Choisir le conjoint
event-new-person = Nouvelle personne…
event-remove-partner = Retirer le conjoint
event-add = Ajouter un événement…
place-placeholder = Ville, village, paroisse…
place-new = Nouveau lieu : { $name }
place-free-text = « { $name } » pour cet événement seulement
picture-choose = Choisir une photo…
picture-remove = Retirer la photo
picture-dialog-title = Choisir une photo de profil
picture-dialog-filter = Images (PNG, JPEG)
duplicate-merge = Fusionner dans cette personne
duplicate-distinct = Ce n’est pas la même personne
parent-form-title = Nouveau parent de { $name }
parent-form-siblings = Aussi parent des frères et sœurs de { $name } : { $names }.
child-form-title = Nouvel enfant de { $name }
child-form-other-parent = Autre parent
child-form-copy-help = Choisissez une personne : elle devient cet enfant. Une personne sans parents rejoint la famille des deux parents, une personne avec un seul parent reçoit l’autre.
child-form-save = Ajouter l’enfant
outside-form-title = Nouvelle personne
outside-form-save = Ajouter la personne
spouse-form-title = Nouveau conjoint de { $name }
spouse-form-note = Partage ce mariage avec { $name }. Sans enfant dans l’arbre, c’est une personne extérieure.
associate-form-note = Fait partie des autres personnes d’un événement de { $name }. Sans lien avec l’arbre, c’est une personne extérieure.
spouse-form-save = Ajouter le conjoint
outside-search-placeholder = { $count ->
    [0] Rechercher une personne extérieure…
    [one] Rechercher parmi { $count } personne…
   *[other] Rechercher parmi { $count } personnes…
}
outside-new = Nouvelle personne extérieure
outside-empty = Aucune personne extérieure pour l’instant. Les personnes extérieures sont liées à la famille, sans que l’on sache encore comment : ajoutez-en une, décrivez-la dans ses notes, et donnez-lui un parent ou un enfant de l’arbre une fois le lien trouvé.
outside-no-match = Aucune personne extérieure ne correspond à cette recherche.
parent-form-copy = Copier une personne existante
parent-form-copy-help = Choisissez une personne de l’arbre : elle devient ce parent et apparaît aux deux endroits de l’arbre.
parent-form-copy-placeholder = Rechercher une personne…
parent-form-new = Ou saisir une nouvelle personne
parent-form-save = Ajouter le parent
parent-form-fix-errors = Corrigez d’abord les champs signalés.
delete-title = Supprimer { $name } ?
delete-summary = { $count ->
    [one] { $name } sera supprimé(e).
   *[other] { $count } personnes seront supprimées : { $name } et { $others ->
        [one] un proche relié à la personne racine seulement par elle
       *[other] { $others } proches reliés à la personne racine seulement par elle
    }.
}
delete-kept = Les personnes encore reliées autrement à la personne racine sont conservées. Vous pouvez annuler la suppression.
delete-confirm = Supprimer
edit-error-both-parents = Cette personne a déjà deux parents.
edit-error-already-parent = Cette personne est déjà un parent de l’enfant.
edit-error-not-parent = Cette personne n’est plus un parent de l’enfant.
edit-error-same-parent = Les deux parents doivent être des personnes différentes.
edit-error-cycle = Une personne ne peut jamais être son propre ancêtre.
edit-error-unique-event = Cette personne a déjà un événement « { $event } ».
edit-error-empty-type = Donnez un nom au nouveau type d’événement.
edit-error-partner = Cet événement ne peut pas être partagé avec un conjoint.
edit-error-already-in-event = Cette personne fait déjà partie de cet événement.
edit-error-link = Cet événement ne peut pas être partagé avec ses autres personnes.
edit-error-not-in-event = Cette personne ne fait plus partie de cet événement de cette façon.
edit-error-parents-differ = Ces deux personnes ont des parents différents : fusionnez d’abord leurs parents.
edit-error-shared-child = Ces deux personnes sont les parents d’un même enfant et ne peuvent pas être fusionnées.
edit-error-same-person = Une personne ne peut pas être fusionnée avec elle-même.
edit-error-root = La personne racine ne peut pas être supprimée.
edit-error-already-root = Cette personne est déjà la personne racine.
edit-error-outside-root = Une personne extérieure ne peut pas devenir la personne racine.

## Settings

settings-title = Paramètres
settings-language = Langue
settings-theme = Thème
settings-theme-light = Clair
settings-theme-dark = Sombre
settings-cards = Fiches
settings-show-married-name = Afficher le nom d’usage
settings-show-married-name-help = Masqué, un nom d’usage déjà saisi est conservé, toujours trouvé par la recherche et exporté.
settings-hide-alive = Masquer « En vie » pour les personnes de plus de 120 ans
settings-hide-alive-help = La case reste visible si elle est déjà cochée, pour pouvoir la décocher.
settings-name-order = Ordre des noms sur les fiches :
settings-name-order-last-name = Nom en premier
settings-name-order-first-names = Prénoms en premier
settings-show-all-first-names = Afficher tous les prénoms sur les fiches
settings-long-names = Quand les prénoms ne tiennent pas sur une ligne :
settings-long-names-grow = Agrandir la fiche
settings-long-names-shrink = Réduire la taille du texte
settings-completion = Fiches complètes
settings-strict-completion = Règles de complétion stricte
settings-strict-completion-help = Une fiche n’est marquée complète que si ses dates de naissance, de décès et de mariage sont exactes : un jour, un mois et une année. Sinon, les dates vagues comme « vers 1850 » comptent. Les statistiques suivent également ce choix.
settings-undo-history = Taille de l’historique d’annulation
settings-undo-history-help = Nombre d’actions pouvant être annulées, de { $min } à { $max }.
settings-warnings = Avertissements
settings-warnings-help = Les avertissements signalent des dates impossibles ou peu vraisemblables par une pastille orange. Décochez ceux dont vous ne voulez pas.
settings-warnings-tick-all = Tout cocher
settings-warnings-untick-all = Tout décocher
settings-warning-death-before-birth = Décès avant la naissance
settings-warning-alive-too-old = Case « En vie » cochée pour une personne de plus de 120 ans
settings-warning-event-before-birth = Événement daté avant la naissance
settings-warning-event-after-death = Événement daté de plus d’un mois après le décès
settings-warning-parent-born-after-child = Parent né après son enfant
settings-warning-parent-too-young = Parent trop jeune à la naissance de son enfant
settings-warning-parent-too-old = Parent trop âgé à la naissance de son enfant
settings-warning-parent-died-before-birth = Parent décédé plus d’un an avant la naissance de son enfant
settings-warning-duplicate-event = Événement saisi plusieurs fois
settings-parent-ages = Âge des parents
settings-parent-youngest = Le plus jeune
settings-parent-oldest = Le plus âgé
settings-parent-ages-help = Un parent plus jeune ou plus âgé que ces âges à la naissance de son enfant reçoit un avertissement, son enfant aussi.
settings-parent-ages-missing = Saisissez les deux âges. En attendant, { $youngest } et { $oldest } restent utilisés.
settings-parent-ages-order = L’âge du plus jeune doit être inférieur à celui du plus âgé. En attendant, { $youngest } et { $oldest } restent utilisés.
settings-updates = Mises à jour
settings-check-updates = Rechercher une nouvelle version au démarrage de Geneiced

## À propos

about-title = À propos de Geneiced
about-version = Version { $version }
about-description = Une application de généalogie simple, faite pour être utilisée hors ligne.
about-licence = Distribué sous la licence MIT.
about-project-page = Page du projet
about-third-party = Licences tierces
about-third-party-missing = Les licences tierces sont installées avec le programme.
about-icons = Icônes
about-icon-application = Icône de l’application :
about-icon-fan-chart = Bouton de l’éventail :
about-icon-fit = Bouton d’ajustement à l’écran :
about-icon-tree-view = Vue en arbre et page Arbre généalogique :
about-icon-outside-persons = Page des personnes extérieures :
about-icon-timeline = Page de la frise chronologique :
about-icon-statistics = Page des statistiques :
about-icon-relationship = Page du calcul de parenté :
about-icon-notes = Page des notes :
language-english = English
language-french = Français

## Notifications

notify-saved = Toutes les modifications sont enregistrées.
notify-save-failed = Les modifications n’ont pas pu être enregistrées : { $error }
notify-unsaved-banner = Certaines modifications ne sont pas encore enregistrées. Appuyez sur Ctrl+S pour réessayer.
notify-undo = Annulation : { $action }
notify-redo = Rétablissement : { $action }
notify-nothing-to-undo = Rien à annuler.
notify-nothing-to-redo = Rien à rétablir.
notify-edit-failed = La modification n’a pas pu être appliquée.
notify-open-failed = L’arbre n’a pas pu être ouvert : { $error }
notify-create-failed = L’arbre n’a pas pu être créé : { $error }
notify-list-failed = Les arbres n’ont pas pu être listés : { $error }
notify-settings-failed = Les paramètres n’ont pas pu être enregistrés : { $error }
notify-update-checking = Recherche de mises à jour…
notify-up-to-date = Vous utilisez la dernière version de Geneiced ({ $version }).
notify-update-check-failed = La recherche de mises à jour a échoué. Vérifiez la connexion à Internet, puis réessayez.
notify-copy-saved = La copie « { $name } » a été enregistrée et ouverte.
notify-copy-failed = La copie n’a pas pu être enregistrée : { $error }
notify-recent-failed = Les arbres ouverts récemment n’ont pas pu être lus : { $error }
notify-skip-failed = La version ignorée n’a pas pu être enregistrée : { $error }
notify-page-not-opened = La page n’a pas pu être ouverte dans le navigateur.
notify-licences-not-opened = Les licences tierces n’ont pas pu être ouvertes.
update-available = Geneiced { $version } est disponible. Vous utilisez la version { $current }.
update-download = Télécharger
update-skip = Ignorer cette version
notify-tree-created = L’arbre « { $name } » a été créé.
notify-tree-settings-failed = Les options d’affichage n’ont pas pu être enregistrées : { $error }
notify-parent-added = Le parent a été ajouté.
notify-parent-copied = La personne a été ajoutée comme parent.
notify-child-added = L’enfant a été ajouté.
notify-child-copied = La personne a été ajoutée comme enfant.
notify-outside-added = La personne extérieure a été ajoutée.
notify-spouse-added = Le conjoint a été ajouté.
notify-joined-tree = { $name } a rejoint l’arbre.
notify-joined-tree-count = { $count } personnes ont rejoint l’arbre.
notify-persons-deleted = { $count ->
    [one] 1 personne a été supprimée.
   *[other] { $count } personnes ont été supprimées.
}
notify-merged = Les deux personnes ont été fusionnées.
notify-both-parents = Cette personne a déjà deux parents.
notify-picture-failed = La photo n’a pas pu être ajoutée : { $error }
notify-date-not-saved = Une date n’a pas été enregistrée. { $error }
notify-exported = L’arbre a été exporté dans { $path }.
notify-export-failed = L’arbre n’a pas pu être exporté : { $error }
notify-export-missing-pictures = { $count ->
    [one] 1 photo n’a pas été trouvée et a été laissée de côté.
   *[other] { $count } photos n’ont pas été trouvées et ont été laissées de côté.
}

## Errors, inserted into notifications

error-database = la base de données a signalé une erreur
error-io = { $path } est inaccessible
error-wrong-file-type = { $path } n’est pas un fichier Geneiced
error-newer-format = il a été créé par une version plus récente de Geneiced
error-corrupted = le fichier de l’arbre est endommagé
error-invalid-content = l’arbre contient des données invalides
error-no-data-directory = le dossier des données utilisateur est introuvable
error-tree-not-found = cet arbre n’existe plus
error-save-failed = des modifications précédentes n’ont pas pu être écrites sur le disque
error-interrupted = l’opération a été interrompue
error-export-picture = la photo { $path } est illisible
error-export-archive = l’archive n’a pas pu être créée
error-unsupported-picture = { $path } n’est pas une image PNG ou JPEG
error-picture-too-large = { $path } est trop volumineux pour une photo de profil
tree-unavailable-newer-format = créé par une version plus récente de Geneiced
tree-unavailable-wrong-file-type = ce n’est pas un fichier Geneiced
tree-unavailable-unreadable = le fichier ne peut pas être lu

## Actions, as shown in undo and redo notifications

command-rename-tree = renommage de l’arbre
command-add-parent = ajout d’un parent
command-remove-parent = retrait d’un parent
command-replace-parent = remplacement d’un parent
command-add-child = ajout d’un enfant
command-add-outside-person = ajout d’une personne extérieure
command-add-spouse = ajout d’un conjoint
command-delete-persons = suppression
command-edit-person = modification d’une personne
command-add-event = ajout d’un événement
command-edit-event = modification d’un événement
command-delete-event = suppression d’un événement
command-edit-place = modification d’un lieu
command-edit-event-type = modification d’un type d’événement
command-merge-persons = fusion
command-merge-events = fusion d’événements
command-mark-distinct = marquage comme personnes différentes
command-dismiss-import-warning = suppression d’un avertissement d’import
command-change-root = changement de personne racine
command-add-note = ajout d’une note
command-edit-note = modification d’une note
command-delete-note = suppression d’une note
command-delete-tag = suppression d’une étiquette

## Dates

date-unknown = Inconnu
date-day-month-year = { $day ->
    [1] 1er
   *[other] { $day }
} { $month } { $year }
date-month-year = { $month } { $year }
date-year = { $year }
date-about = vers { $date }
date-before = avant { $date }
date-after = après { $date }
date-between = entre { $start } et { $end }
# Formes courtes, avec les années seules, par exemple dans l’éventail.
date-short-unknown = ?
date-short-about = v. { $year }
date-short-before = av. { $year }
date-short-after = ap. { $year }
date-short-between = { $start }/{ $end }
month-1 = janvier
month-2 = février
month-3 = mars
month-4 = avril
month-5 = mai
month-6 = juin
month-7 = juillet
month-8 = août
month-9 = septembre
month-10 = octobre
month-11 = novembre
month-12 = décembre

## Heredis import: description lines, roles, sources and the leftover report.

import-line-title = Titre : { $value }
import-line-time = Heure : { $value }
import-line-precise-place = Lieu précis : { $value }
import-line-cause = Cause : { $value }
import-line-age = Âge sur l’acte : { $value }
import-line-husband-age = Âge de l’époux sur l’acte : { $value }
import-line-wife-age = Âge de l’épouse sur l’acte : { $value }
import-line-to-search = Acte à rechercher
import-line-private = Confidentiel dans Heredis
import-line-union = Union : { $value }
import-line-role = { $role } : { $name }
import-line-role-details = { $role } : { $name } ({ $details })
import-link-age = âge : { $value }
import-line-prefix = Préfixe du nom : { $value }
import-line-suffix = Suffixe du nom : { $value }
import-role-declarant = Déclarant
import-role-registrar = Officier de l’état civil
import-role-officiant = Officiant
import-role-godparent = { $sex ->
    [male] Parrain
    [female] Marraine
   *[other] Parrain ou marraine
}
import-role-present = { $sex ->
    [female] Présente
   *[other] Présent
}
import-role-witness = Témoin
import-role-notary = Notaire
import-role-father = Père
import-role-mother = Mère
import-role-head = Chef de ménage
import-role-wife = Épouse du chef de ménage
import-role-child = Enfant du chef de ménage
import-role-household = Membre du ménage
import-role-other = Rôle Heredis { $code }
import-source-reference = Cote : { $value }
import-source-archive = Archivage : { $value }
import-source-repository = Dépôt : { $value }
import-source-date = Date : { $value }
import-source-transcription = Transcription : { $value }
import-source-citation = Citation : { $value }
import-report-title = Rapport d’import Heredis
import-report-file = Fichier : { $name } ({ $version })
import-report-tree = Arbre : { $name }
import-report-date = Importé le { $date }
import-report-intro = Ce rapport liste ce que l’import n’a pas pu lire, a modifié ou a laissé de côté. Il est figé : il ne suit pas les modifications faites ensuite. Une copie du fichier d’origine est gardée à côté de lui.
import-report-counts = { $persons } personnes, { $events } événements, { $places } lieux, { $warnings } avertissements d’import.
import-report-section-warnings = Valeurs modifiées ou non comprises
import-report-section-persons = Non importé, par personne
import-report-section-places = Détails des lieux non importés
import-report-section-other = Autres éléments non importés
import-report-none = Rien.
import-report-person = { $name } ({ $dates })
import-report-no-descendants = Marqué dans Heredis comme sans postérité
import-report-no-union = Marqué dans Heredis comme sans alliance
import-report-signature = Code de signature Heredis : { $code }
import-report-filiation = Code de filiation Heredis : { $code }
import-report-father-not-found = Père marqué dans Heredis comme introuvable
import-report-mother-not-found = Mère marquée dans Heredis comme introuvable
import-report-confidential = Marqué comme confidentiel dans Heredis
import-report-link = Lien avec { $name } (type de lien Heredis { $code })
import-report-link-comment = Lien avec { $name } (type de lien Heredis { $code }) : { $comment }
import-report-media = Média non importé : { $path }
import-report-media-event = Média de « { $event } » non importé : { $path }
import-report-media-union = Média de l’union avec { $name } non importé : { $path }
import-report-union-note = Note de l’union avec { $name } : { $note }
import-report-union-kind = Type de l’union avec { $name } : { $note }
import-report-second-event = Un autre « { $event } » a été importé comme un événement personnalisé de ce nom
import-report-place = { $name } : { $details }
import-report-region = région { $value }
import-report-place-code = code { $value }
import-report-coordinates = coordonnées { $latitude }, { $longitude }
import-report-place-note = note : { $value }
import-report-root-not-found = La personne racine (de cujus) indiquée par Heredis n’est pas dans le fichier : { $name } a été pris comme personne racine.
import-report-unused-place = Lieu utilisé par aucun événement : { $name }
import-report-unused-source = Source citée par aucun événement importé : { $title }
import-report-source-media = Média de la source « { $title } » non importé : { $path }
import-report-place-media = Média du lieu « { $name } » non importé : { $path }
import-report-event-without-person = « { $event } » sans personne dans le fichier, non importé ({ $date })

## GEDCOM import: description and note lines, roles, facts and the leftover report.

import-line-type = Type : { $value }
import-line-address = Adresse : { $value }
import-line-contact = Contact : { $value }
import-line-agency = Organisme : { $value }
import-line-date-phrase = Date telle qu’écrite : { $value }
import-line-source = Source : { $value }
import-line-fact = { $name } : { $value }
import-role-associated = Personne associée
import-role-child-of = Enfant
import-role-clergy = Membre du clergé
import-role-friend = { $sex ->
    [female] Amie
   *[other] Ami
}
import-role-multiple = { $sex ->
    [female] Née ensemble (jumelle...)
   *[other] Né ensemble (jumeau...)
}
import-role-neighbour = { $sex ->
    [female] Voisine
   *[other] Voisin
}
import-role-parent = Parent
import-role-spouse = { $sex ->
    [female] Épouse
   *[other] Époux
}
import-pedigree-adopted = adoption
import-pedigree-foster = placement
import-source-author = Auteur : { $value }
import-source-publication = Publication : { $value }
import-source-page = Page : { $value }
import-source-quality = Fiabilité (0 à 3) : { $value }
import-fact-adoption = Adoption
import-fact-annulment = Annulation du mariage
import-fact-banns = Bans
import-fact-bar-mitzvah = Bar-mitsva
import-fact-bat-mitzvah = Bat-mitsva
import-fact-blessing = Bénédiction
import-fact-burial = Inhumation
import-fact-caste = Caste
import-fact-census = Recensement
import-fact-children = Nombre d’enfants
import-fact-confirmation = Confirmation
import-fact-cremation = Crémation
import-fact-description = Description physique
import-fact-divorce = Divorce
import-fact-divorce-filed = Demande de divorce
import-fact-education = Instruction
import-fact-emigration = Émigration
import-fact-engagement = Fiançailles
import-fact-event = Événement
import-fact-first-communion = Première communion
import-fact-graduation = Diplôme
import-fact-identification = Numéro d’identification
import-fact-immigration = Immigration
import-fact-marriages = Nombre de mariages
import-fact-marriage-contract = Contrat de mariage
import-fact-marriage-licence = Autorisation de mariage
import-fact-marriage-settlement = Convention matrimoniale
import-fact-nationality = Nationalité
import-fact-naturalisation = Naturalisation
import-fact-occupation = Profession
import-fact-ordination = Ordination
import-fact-other = Fait
import-fact-probate = Homologation du testament
import-fact-property = Biens
import-fact-religion = Religion
import-fact-residence = Domicile
import-fact-retirement = Retraite
import-fact-social-security = Numéro de sécurité sociale
import-fact-title = Titre
import-fact-will = Testament
import-report-title-gedcom = Rapport d’import GEDCOM
import-report-structure = Non importé : { $text }
import-report-event-structure = Détail de « { $event } » non importé : { $text }
import-report-union-structure = Détail de l’union avec { $name } non importé : { $text }
import-report-source-structure = Détail de la source « { $title } » non importé : { $text }
import-report-other-parents = Autres parents non importés : { $names }
import-report-other-parents-kind = Autres parents non importés : { $names } ({ $kind })
import-report-parents-kind = Les parents ont été importés sans leur type de lien : { $kind }
import-report-parents-loop = Parents non importés, car cette personne serait son propre ancêtre : { $names }
import-report-encoding = Le fichier indique que son texte est encodé en « { $name } », ce qui n’a pas pu être suivi : vérifiez les lettres accentuées
import-report-encoding-unknown = Le fichier n’indique pas comment son texte est encodé : vérifiez les lettres accentuées
import-report-file-note = Note du fichier : { $note }
import-report-line = Ligne non comprise : { $text }
import-report-unused-note = Note utilisée par aucun élément importé : { $note }

## Import dialog, its summary and the import warnings.

import-title = Importer un arbre
import-intro = Créez un nouvel arbre à partir d’un fichier GEDCOM (.ged, versions 7 et 5.5), d’une archive GEDZIP (.gdz) ou d’un fichier Heredis (.heredis, Heredis 20.2 uniquement).
import-original = Le fichier n’est pas modifié. Une copie est gardée avec le nouvel arbre, à côté d’un rapport d’import.
import-warnings-help = Chaque valeur que l’import a modifiée ou n’a pas pu lire (calendriers, dates approximatives, photos) reçoit un avertissement d’import sur la fiche de sa personne.
import-choose = Choisir un fichier…
import-checking = Vérification du fichier…
import-file = Fichier
import-name = Nom du nouvel arbre
import-root = Personne racine
import-root-help = La personne à partir de laquelle l’arbre est construit. La première personne du fichier est proposée, et la personne racine peut être changée plus tard.
import-button = Importer
import-busy = Import en cours…
import-dialog-title = Choisir un fichier à importer
import-dialog-filter = Fichiers GEDCOM, GEDZIP et Heredis
notify-import-failed = L’import a échoué : { $error }
error-heredis-not-heredis = { $path } n’est pas un fichier Heredis
error-heredis-version = ce fichier Heredis est de la version { $version }, et seuls les fichiers de Heredis 20.2 (version 713) peuvent être importés
error-heredis-read = le fichier Heredis ne peut pas être lu
error-heredis-inconsistent = le fichier Heredis contient des données qui ne peuvent pas être importées
error-heredis-empty = le fichier Heredis ne contient aucune personne
error-gedcom-not-gedcom = { $path } n’est pas un fichier GEDCOM
error-gedcom-version = ce fichier GEDCOM est de la version { $version }, et seules les versions 7 et 5.5 peuvent être importées
error-gedcom-read = { $path } ne peut pas être lu
error-gedcom-too-large = { $path } est trop volumineux pour être importé
error-gedcom-inconsistent = le fichier GEDCOM contient des données qui ne peuvent pas être importées
error-gedcom-empty = le fichier GEDCOM ne contient aucune personne
import-summary-title = Import terminé
import-summary-tree = L’arbre « { $name } » est ouvert.
import-summary-persons = Personnes de l’arbre
import-summary-outside = Personnes extérieures
import-summary-events = Événements
import-summary-places = Lieux
import-summary-pictures = Photos
import-summary-warnings = Avertissements d’import
import-summary-left-out = Éléments non importés
import-summary-report = Le rapport liste tout ce qui a été modifié ou non importé. Il est gardé avec l’arbre : { $path }
import-summary-open-report = Ouvrir le rapport
notify-report-not-opened = Le rapport ne peut pas être ouvert : { $path }
full-card-dismiss = Ignorer
stats-import-warnings = Avertissements d’import
stats-import-warnings-help = Valeurs que l’import a modifiées ou n’a pas pu lire, des plus proches de la personne racine aux plus éloignées. Cliquez sur un nom pour afficher la personne et vérifier la valeur, puis ignorez l’avertissement avec sa croix ×.
stats-import-warnings-count = { $count ->
    [one] { $value } avertissement d’import à vérifier
   *[other] { $value } avertissements d’import à vérifier
}
stats-import-warning-dismiss = Ignorer cet avertissement

## Échecs au démarrage, dans une boîte de message

fatal-start-failed = Geneiced n’a pas pu démarrer.
fatal-graphics-failed = Geneiced n’a pas pu utiliser la carte graphique. Il lui faut une carte graphique prenant en charge DirectX 12 ou Vulkan ; mettre à jour son pilote peut aider.
fatal-panic = Geneiced s’est arrêté à cause d’une erreur inattendue.
fatal-log = Le journal, dans { $path }, peut en dire plus.
