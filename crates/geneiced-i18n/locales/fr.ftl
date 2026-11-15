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
tree-truncated = { $count ->
    [one] L’arbre est trop grand pour être affiché entièrement : 1 génération est affichée.
   *[other] L’arbre est trop grand pour être affiché entièrement : { $count } générations sont affichées.
}
tree-unavailable = L’arbre ne peut pas être affiché.

## Summary and full cards

card-sosa = Sosa { $number }
card-birth = ° { $date }
card-death = † { $date }
full-card-married-name = Nom d’usage : { $name }
full-card-nicknames = Surnoms : { $names }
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
full-card-no-events = Aucun événement enregistré.
full-card-notes = Notes
full-card-place = Lieu : { $place }
full-card-source = Source : { $source }
full-card-with = Avec
event-birth = Naissance
event-baptism = Baptême
event-marriage = Mariage
event-death = Décès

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
