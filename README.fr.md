# Lexique

[English](README.md) · [简体中文](README.zh-CN.md) · **Français**

Un dictionnaire français, des tableaux de conjugaison, un carnet de notes et la révision espacée, réunis sur votre ordinateur. Aucun compte nécessaire. Vos données d’apprentissage restent sur votre appareil.

![Dictionnaire avec le thème Neo-Ink](docs/screenshots/dictionary-neo-ink.png)

## Apprendre à partir de ses lectures

- **Dictionnaires hors ligne.** Sens français–anglais–chinois, dictionnaires FreeDict complémentaires et vos fichiers MDX. Conservez définitions, exemples et sources. Les fréquences Lexique 3.83 aident à choisir les mots à apprendre ; importez votre classement CECR.
- **Conjugaison.** Recherchez les formes répertoriées dans 23 sections de modes et de temps, y compris les expressions pronominales. Repérez les correspondances, choisissez la coloration et enregistrez l’ordre des tableaux.
- **Notes et révision.** Vocabulaire, exemples et grammaire avec catégories communes et échanges CSV, Markdown et ZIP. FSRS 6 planifie les cartes de sens, d’écoute et de grammaire, avec annulation de la dernière évaluation.
- **Lecture et traduction.** Capture de texte sélectionné, OCR français hors ligne sur une zone d’écran, texte original modifiable. Configurez votre service DeepL ou compatible OpenAI.
- **Voix hors ligne.** Supertonic 3 fonctionne sur le processeur, avec voix française féminine et masculine. Mots, exemples et conjugaisons partagent une vitesse de lecture approximative de 80 à 240 WPM.
- **Un espace de travail sobre.** Interface française, anglaise ou chinoise, thèmes papier interchangeables, protection des modifications et sauvegarde locale avec restauration.

### Aperçu des modules (thème Neo-Ink)

**Conjugaison** — 23 sections de modes et de temps, mise en évidence des correspondances, modes de coloration et ordre personnalisé :

![Conjugaison](docs/screenshots/conjugation.png)

**Carnet de vocabulaire et de grammaire** — éditeur double volet avec catégories, indicateurs de fréquence et import/export CSV, Markdown et ZIP :

![Carnet de vocabulaire](docs/screenshots/notebook.png)

**Révision espacée** — espace dédié FSRS 6 pour les cartes de reconnaissance, d’écoute et de grammaire :

![Révision espacée](docs/screenshots/flashcards.png)

**Traduction et OCR hors ligne** — texte modifiable, OCR français par capture d’écran et traduction DeepL ou compatible OpenAI :

![Traduction et OCR](docs/screenshots/translation-ocr.png)

## Thèmes papier interchangeables

Lexique permet de basculer à tout moment entre trois thèmes papier intégrés depuis **Réglages → Interface**, indépendamment de la langue de l’interface (**Français**, **English** ou **简体中文**) :

| Thème | Apparence et comportement |
| --- | --- |
| **Encre chinoise (Neo-Ink, par défaut)** | Teintes de papier de riz chaud, paysage à l’encre en arrière-plan et titres calligraphiques discrets. |
| **Encre électronique (E-Ink)** | Surface monochrome à fort contraste, bordures nettes, sans ombres ni transitions superflues. |
| **Encre électronique grise (Grayscale E-Ink)** | Surfaces gris chaud superposées avec accents fonctionnels sobres (ardoise, mousse et terre cuite). |

### Encre électronique (E-Ink)

Consultation du dictionnaire et carnet de notes avec le thème **E-Ink** à fort contraste :

![Dictionnaire avec le thème E-Ink](docs/screenshots/themes-eink.png)

![Carnet de vocabulaire avec le thème E-Ink](docs/screenshots/themes-eink-notebook.png)

### Encre électronique grise (Grayscale E-Ink)

Dictionnaire et panneau **Réglages → Interface** (sélecteur de langue et de thème) avec le thème **Grayscale E-Ink** :

![Dictionnaire avec le thème Grayscale E-Ink](docs/screenshots/themes-gray-eink.png)

![Paramètres de langue et de thème avec le thème Grayscale E-Ink](docs/screenshots/themes-gray-eink-settings.png)

## Télécharger et installer

Téléchargez les paquets Lite ou Full pour Windows 11 x64 et macOS dans [Lexique v0.1.0](https://github.com/zardonc/lexique/releases/tag/v0.1.0). Les ressources vocales séparées de chaque plateforme sont disponibles dans [speech-assets-v1](https://github.com/zardonc/lexique/releases/tag/speech-assets-v1), et les ressources OCR ONNX optionnelles dans [ocr-onnx-v1](https://github.com/zardonc/lexique/releases/tag/ocr-onnx-v1).

| Plateforme | Lite | Full | Ressources vocales séparées |
| --- | --- | --- | --- |
| Windows 11 x64 | ZIP portable | ZIP portable avec voix hors ligne | ZIP vocal Windows x64 |
| macOS Apple Silicon arm64 | DMG non signé | DMG non signé avec voix hors ligne | ZIP vocal macOS arm64 |
| macOS Intel x64 | DMG non signé | DMG non signé avec voix hors ligne | ZIP vocal macOS x64 |

Lite et Full contiennent les mêmes dictionnaires, conjugaisons, fréquences et ressources OCR. Lite exclut uniquement le pack vocal. Chaque téléchargement est accompagné d’un fichier `.sha256`.

- **Windows :** décompressez tout le ZIP dans un dossier accessible en écriture, puis ouvrez `Lexique.exe`. WebView2 est nécessaire. Conservez le dossier voisin `Lexique-data/` lors d’une mise à jour ou d’un déplacement, après avoir fermé l’application.
- **macOS :** montez le DMG et glissez Lexique dans Applications. Si macOS bloque l’application non signée, tentez de l’ouvrir, puis utilisez Réglages Système → Confidentialité et sécurité → Ouvrir quand même. La construction native en CI et la synthèse vocale sur CPU sont vérifiées ; la validation de l’interface et sur appareil reste à effectuer.
- **Ajouter la voix hors ligne à Lite :** ouvrez **Réglages → Voix** pour télécharger le ZIP de votre plateforme ou importer un ZIP local. Les deux parcours sont vérifiés sous Windows ; l’installation via l’interface macOS reste à tester sur appareil. Lexique vérifie l’archive entière avant de la décompresser dans le dossier utilisateur. Les ressources immuables `speech-assets-v1` sont réutilisables entre versions ; Full inclut déjà la voix hors ligne.

## Limites actuelles

Les rubriques Vocabulaire thématique et Exercices sont marquées `pending` ; leurs entrées dans la barre latérale sont temporairement masquées tout en conservant les index et libellés pour la suite du développement. La synchronisation cloud est exclue de cette version. Les médias MDD personnalisés, le CECR par défaut et certaines traductions anglaises des verbes ont des limites de couverture distinctes. La validation sur Mac et sur machine vierge, la signature et la notarisation restent à réaliser. Voir les [vérifications](docs/verification.md).

## Technique et logiciel libre

Tauri 2, React et TypeScript, Rust et SQLite. Le cœur FSRS peut aussi être compilé en WASM. Tesseract OCR et Supertonic 3 fonctionnent localement. L’aperçu web de développement ne conserve pas les données d’apprentissage.

Le code de l’application est sous [licence MIT](LICENSE). Les dictionnaires, polices, modèles et bibliothèques conservent leurs licences propres, incluses dans les paquets ; les modèles Supertonic sont soumis aux restrictions OpenRAIL-M. Voir les [conditions d’intégration](docs/development-readiness.md).

Si Lexique vous aide à apprendre le français, ajoutez une **Star** au projet. Signalez un problème ou proposez une amélioration dans les [Issues](https://github.com/zardonc/lexique/issues). Les instructions de construction et de test figurent dans [Development](docs/development.md).
