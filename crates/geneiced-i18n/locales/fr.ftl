## Application

app-title = Geneiced
window-title-tree = { $tree } — Geneiced
loading-tree = Ouverture de l’arbre…
loading-library = Ouverture de la bibliothèque…
unknown = Inconnu

## Menu bar

menu-file = Fichier
menu-file-new-tree = Nouvel arbre…
menu-file-open-tree = Ouvrir un arbre…
menu-toggle-navigation = Afficher ou masquer la navigation

## Navigation bar

nav-family-tree = Arbre généalogique
nav-timeline = Frise chronologique
nav-statistics = Statistiques
nav-relationship = Calcul de parenté
nav-export = Export
nav-settings = Paramètres

## Start-up

welcome-title = Bienvenue dans Geneiced
welcome-subtitle = Commencez par créer votre premier arbre généalogique.
welcome-create-tree = Créer un nouvel arbre
welcome-open-tree = Ouvrir un arbre existant
library-error-title = La bibliothèque ne peut pas être ouverte
library-error-help = Geneiced enregistre vos arbres dans { $path }. Vérifiez que ce dossier est accessible, puis redémarrez l’application.

## Dialogs

dialog-cancel = Annuler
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
open-tree-unavailable = Impossible à ouvrir : { $reason }

## Persons

person-first-names = Prénoms
person-first-names-placeholder = Séparés par des espaces
person-last-name = Nom (nom de naissance)
person-sex = Sexe
person-married-name = Nom d’usage
person-nicknames = Surnoms
person-nicknames-placeholder = Séparés par des virgules
sex-male = H
sex-female = F
sex-unknown = Inconnu
sex-male-long = Homme
sex-female-long = Femme
sex-unknown-long = Inconnu

## Pages

page-not-available = Cette page sera disponible dans une prochaine version.
## Family tree page

tree-search-placeholder = Rechercher une personne…
tree-search-no-results = Aucune personne trouvée.
tree-search-more-results = Seuls les { $count } premiers résultats sont listés : précisez la recherche.
tree-search-result-birth = Naissance : { $date }
tree-generations = Générations
tree-generations-all = Toutes
tree-fit = Ajuster à l’écran
tree-show-root = Personne racine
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

timeline-count = { $count ->
    [one] { $count } événement
   *[other] { $count } événements
}
timeline-exact-only = Seuls les événements à date exacte (jour, mois et année) sont affichés.
timeline-types = Types d’événements
timeline-types-hidden = { $count ->
    [one] { $count } type masqué
   *[other] { $count } types masqués
}
timeline-types-all = Tout afficher
timeline-types-none = Tout masquer
timeline-fit = Ajuster à l’écran
timeline-empty = Aucun événement n’a encore de date exacte.
timeline-empty-filtered = Aucun événement des types choisis n’a de date exacte.
timeline-chip = { $event } · { $names }
timeline-couple = { $first } et { $second }
timeline-card-help = Cliquez sur un nom pour afficher la personne dans l’arbre.

## Summary and full cards

card-sosa = Sosa { $number }
card-birth = ° { $date }
card-death = † { $date }
full-card-profession = Profession
full-card-parents = Parents
full-card-partners = { $count ->
    [one] Conjoint
   *[other] Conjoints
}
full-card-children = { $count ->
    [one] Enfant
   *[other] Enfants
}
full-card-events = Événements
full-card-notes = Notes
full-card-notes-placeholder = Notes sur cette personne
full-card-warnings = Alertes sur les données
full-card-duplicates = Doublons possibles
warning-death-before-birth = Le décès est daté avant la naissance.
warning-event-before-birth = L’événement « { $event } » est daté avant la naissance.
warning-event-after-death = L’événement « { $event } » est daté après le décès.
warning-born-after-child = Né(e) après son enfant { $name }.
warning-parent-born-after = Son parent { $name } est né(e) après cette personne.
event-birth = Naissance
event-baptism = Baptême
event-marriage = Mariage
event-death = Décès

## Editing

menu-add-parent = Ajouter un parent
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
event-source-placeholder = D’où vient cette information
event-type-other = Autre…
event-type-name-placeholder = Nom du nouveau type, puis Entrée
event-remove = Supprimer
event-partner-none = Personne (seul)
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
parent-form-copy = Copier une personne existante
parent-form-copy-help = Choisissez une personne de l’arbre : elle devient ce parent et apparaît aux deux endroits de l’arbre.
parent-form-copy-placeholder = Rechercher une personne…
parent-form-new = Ou saisir une nouvelle personne
parent-form-save = Ajouter le parent
parent-form-fix-errors = Corrigez d’abord les champs signalés.
delete-title = Supprimer { $name } ?
delete-summary = { $count ->
    [one] { $name } sera supprimé(e).
   *[other] { $count } personnes seront supprimées : { $name } et { $ancestors ->
        [one] un de ses ancêtres
       *[other] { $ancestors } de ses ancêtres
    }.
}
delete-kept = Les ancêtres encore reliés à la personne racine par une autre lignée sont conservés. Vous pouvez annuler la suppression.
delete-confirm = Supprimer
edit-error-both-parents = Cette personne a déjà deux parents.
edit-error-already-parent = Cette personne est déjà un parent de l’enfant.
edit-error-cycle = Une personne ne peut jamais être son propre ancêtre.
edit-error-unique-event = Cette personne a déjà un événement « { $event } ».
edit-error-empty-type = Donnez un nom au nouveau type d’événement.
edit-error-partner = Cet événement ne peut pas être partagé avec un conjoint.
edit-error-parents-differ = Ces deux personnes ont des parents différents : fusionnez d’abord leurs parents.
edit-error-shared-child = Ces deux personnes sont les parents d’un même enfant et ne peuvent pas être fusionnées.
edit-error-same-person = Une personne ne peut pas être fusionnée avec elle-même.
edit-error-root = La personne racine ne peut pas être supprimée.

## Settings

settings-title = Paramètres
settings-language = Langue
settings-theme = Thème
settings-theme-light = Clair
settings-theme-dark = Sombre
settings-undo-history = Taille de l’historique d’annulation
settings-undo-history-help = Nombre d’actions pouvant être annulées, de { $min } à { $max }.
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
notify-tree-created = L’arbre « { $name } » a été créé.
notify-tree-settings-failed = Les options d’affichage n’ont pas pu être enregistrées : { $error }
notify-parent-added = Le parent a été ajouté.
notify-parent-copied = La personne a été ajoutée comme parent.
notify-persons-deleted = { $count ->
    [one] 1 personne a été supprimée.
   *[other] { $count } personnes ont été supprimées.
}
notify-merged = Les deux personnes ont été fusionnées.
notify-both-parents = Cette personne a déjà deux parents.
notify-picture-failed = La photo n’a pas pu être ajoutée : { $error }
notify-date-not-saved = Une date n’a pas été enregistrée. { $error }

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
error-unsupported-picture = { $path } n’est pas une image PNG ou JPEG
error-picture-too-large = { $path } est trop volumineux pour une photo de profil
tree-unavailable-newer-format = créé par une version plus récente de Geneiced
tree-unavailable-wrong-file-type = ce n’est pas un fichier Geneiced
tree-unavailable-unreadable = le fichier ne peut pas être lu

## Actions, as shown in undo and redo notifications

command-rename-tree = renommage de l’arbre
command-add-parent = ajout d’un parent
command-delete-persons = suppression
command-edit-person = modification d’une personne
command-add-event = ajout d’un événement
command-edit-event = modification d’un événement
command-delete-event = suppression d’un événement
command-edit-place = modification d’un lieu
command-edit-event-type = modification d’un type d’événement
command-merge-persons = fusion
command-mark-distinct = marquage comme personnes différentes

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
