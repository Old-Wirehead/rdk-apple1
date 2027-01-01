//! # apple1-rdk — l'Apple 1 sur RDK-Interface-Commune
//!
//! Version **2.0** du Retro Dev Kit Apple 1 (Linux). Tout ce qui est commun
//! (fenêtre principale, barre d'icônes, éditeur, moniteur, Dump, débogueur,
//! désassemblage, bibliothèque, assistant, préférences, barre d'état…) vient
//! de **RDK-Interface-Commune** (dépendance Git ; la révision utilisée est
//! dans `Cargo.toml`). Ce paquet ne contient que **la liaison** entre la
//! machine de la v1.0 (`apple1-core` : 6502 NMOS, PIA 6820/6821, Woz Monitor,
//! ACI, terminal 40 × 24) et l'interface : [`MachineApple1`] implémente le trait
//! [`rdk_pilotes::Machine`] et ses pilotes, comme le demande
//! `manifest-apple1.md`. Sa structure et ses accès sont ici ; les pilotes sont
//! dans le dossier `machine/`, un fichier par sujet.
//!
//! | Pilote | Ce que fait l'Apple 1 |
//! |---|---|
//! | `clavier-machine` | touches → ASCII 7 bits en majuscules ; Retour arrière = `_` ; clavier QWERTY dessiné sans pavé numérique |
//! | `video-numerique` | moniteur monochrome : terminal 40 × 24, ROM de caractères 2513, 280 × 192, curseur `@` clignotant ; moniteur couleur : carte GEN2 (280 × 192) ou P-LAB (TMS9918A, 256 × 192) |
//! | `video-couleur` | option du pilote précédent : les deux moniteurs, palette des 16 couleurs GEN2 |
//! | `video-analogique` | vide (pas de signal composite émulé) |
//! | `dump-memoire`, `debogueur-memoire` | `$0000`–`$FFFF`, ROM en lecture seule ; variables du BASIC lues dans sa table |
//! | `debogueur-processeur` | liste commune du 6502 ; Pas, Par-dessus, Sortir, Continuer, Pause, Exécuter jusqu'à |
//! | `desassembleur-memoire` | 6502 NMOS, étiquettes du Woz Monitor, de l'ACI et du programme assemblé |
//! | `editeur-machine` | ▶ Lancer : comme la v1.0, le listing BASIC est tapé dans le BASIC (`E000R`, les lignes, `RUN`) ; assembleur 6502 rangé puis `xxxxR` ; ⏹ = RESET |
//! | `editeur-memoire` | ⬇ RAM : listing BASIC tapé sans `RUN`, ou code assemblé |
//! | `biblio-memoire` | `.wav`/`.aif` (cassette ACI, cassettes connues de la v1.0 reconnues), `.woz` (dump du Woz Monitor ; anciens `.txt`, `.mon`, `.apl` en lecture), `.dump` et Intel `.hex` (formats communs), `.bin`, `.prg`, art ASCII (`.txt`, `.png`, `.jpg`) ; chargement ⚡ rapide ou 📼 par la cassette ; Play = `xxxxR` ou `E2B3R` + `RUN` |
//! | `cassette-machine` | entrée : échantillons à 44 100 Hz vers le comparateur de l'ACI ; sortie : signal de l'ACI rendu à 44 100 Hz |
//! | `syntaxe-basic`, `syntaxe-asm` | BASIC entier de l'Apple 1, assembleur 6502 de la v1.0 |
//! | `machine-etat` | marche, vitesse, PC, mémoire, BASIC, moniteur, modes GEN2 et P-LAB, cassette, enregistrement |
//! | `rom-machine` (0.1.5) | ROM réelle = votre Integer BASIC d'origine (`ROM/integer_basic.bin`, 4 Ko, reconnu par sa signature) ; Émulation = RDK G2 Basic intégré |
//! | les autres | vides (pas de souris, joystick, imprimante ni ports sur l'Apple 1) |
//!
//! **Cartes** (comme la v1.0) : la carte couleur GEN2 d'Uncle Bernie et la
//! carte graphique P-LAB (TMS9918A, CodeTank) sont des périphériques de la
//! machine, branchés par les boutons Périphériques du manifeste ; leurs
//! réglages sont gardés dans `apple1-rdk.cfg` (module [`options`]).
//!
//! **ROM** : seules celles de la v1.0 sont dans le dépôt (Woz Monitor, ACI,
//! 2513). Le BASIC par défaut est, comme en v1.0, **RDK G2 Basic** (clone
//! « salle blanche » du kit, MIT, intégré au cœur) : c'est le mode
//! « Émulation » du bouton commun. Le BASIC d'origine n'est **pas** fourni :
//! l'utilisateur qui le préfère pose sa copie `integer_basic.bin` (4 Ko) dans
//! `RDK librairies/Apple 1/ROM/` ; reconnue, elle libère « ROM réelle ».
//!
//! **Fenêtres de la machine** (v1.0) : programmateur d'EPROM (minipro,
//! Intel HEX), Photo → ASCII, réglages de l'écran vintage et du phosphore,
//! sauvegarde de la mémoire. L'interface commune n'a pas de fenêtre propre à
//! une machine : elles sont dessinées par [`fenetres`] avec le contexte egui
//! reçu au lancement ([`MachineApple1::contexte`]).
//!
//! **Bibliothèque** (0.1.5) : `Documents/RDK librairies/Apple 1/`, lue dans
//! les préférences communes à chaque usage ([`MachineApple1::bibliotheque`]).
//!
//! **Repris aussi de la v1.0** (modules lus dans ses sources, [`v1`]) : son
//! et oscilloscope de la cassette ([`cassette`]), réglages par programme
//! `programs.json` ([`programmes`]), projets GitHub et « Tester le dernier
//! build » ([`projets_github`]), état de la machine `.a1state` (menu 📸 État
//! de l'interface commune 0.1.7).
//!
//! **Langues** (0.1.7) : français, anglais, allemand, russe, espagnol,
//! italien, portugais, selon la langue de l'interface commune ([`i18n`]).

pub mod art;
pub mod ascii_outil;
pub mod cassette;
pub mod clavier;
pub mod contrat_1_1;
pub mod couleur;
pub mod crt;
pub mod ecran;
pub mod fenetres;
pub mod i18n;
mod machine;
pub mod miniature;
pub mod options;
pub mod programmes;
pub mod projets_github;
pub mod prom;
pub mod reconnus;
pub mod syntaxe;
pub mod v1;

pub use machine::basic::{basic_sous_un_autre_nom, touches_basic};
pub use machine::bibliotheque::description_programme;
pub use machine::debogueur::ETIQUETTES;

use apple1_core::debug::{Debugger, Symbols};
use apple1_core::machine::Config;
use apple1_core::program::Program;
use apple1_core::Machine as Apple1;
use machine::debogueur::symboles_de_base;
use options::Options;
use rdk_pilotes::{ErreurPilote, Marche, ModeRom, Moniteur, Vitesse};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// Version de l'application RDK Apple 1.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Fréquence d'échantillonnage du pilote `cassette-machine` (entrée et sortie).
pub const FREQUENCE_CASSETTE: u32 = 44_100;

/// Variable d'environnement qui peut désigner la copie du BASIC (déclarée
/// dans le manifeste des ROM : la partie commune l'essaie en premier).
pub const VARIABLE_BASIC: &str = "RDK_APPLE1_BASIC";

/// Fichier du BASIC d'origine de l'utilisateur, dans `ROM/` de la bibliothèque.
pub const FICHIER_BASIC: &str = "integer_basic.bin";
/// Taille du BASIC d'origine ($E000-$EFFF).
pub const TAILLE_BASIC: usize = 4096;
/// Identifiant du jeu de ROM (préférences communes).
pub const JEU_ROM: &str = "origine";

/// Démarrage à chaud du BASIC (le programme en mémoire est gardé).
pub const BASIC_CHAUD: &str = "E2B3R";

/// Boutons des cartes et réglages de la v1.0 (Préférences et barre « Cartes »).
pub const BOUTON_GEN2: &str = "gen2";
pub const BOUTON_GEN2_50HZ: &str = "gen2-50hz";
pub const BOUTON_ACCOLADES: &str = "gen2-accolades";
pub const BOUTON_PLAB: &str = "plab";
pub const BOUTON_PLAB_NMI: &str = "plab-nmi";
pub const BOUTON_CODETANK: &str = "codetank";
pub const BOUTON_SOURCE: &str = "source-couleur";
/// 2.0 : fenêtres et réglages de la machine (v1.0 : barre d'outils).
pub const BOUTON_ECRAN_VINTAGE: &str = "ecran-vintage";
pub const BOUTON_REGLAGES_ECRAN: &str = "reglages-ecran";
pub const BOUTON_ASCII: &str = "photo-ascii";
pub const BOUTON_SAUVER: &str = "sauver";
pub const BOUTON_CHARGEMENT_CASSETTE: &str = "chargement-cassette";
pub const BOUTON_EXEMPLES: &str = "exemples";
/// v1.0 : oscilloscope de la cassette (le son et ⏺ sont dans le groupe
/// Cassette de l'interface commune depuis le contrat 1.3.0 : les boutons
/// « 🔊 Son » et « ⏺ Sortie ACI » de la machine sont retirés, choix de
/// Wirehead du 29/11/2026).
pub const BOUTON_OSCILLOSCOPE: &str = "oscilloscope";
/// v1.0 : ⚙ réglages par programme (`programs.json`).
pub const BOUTON_REGLAGES_PROGRAMME: &str = "reglages-programme";
/// v1.0 : projets GitHub et « Tester le dernier build ».
pub const BOUTON_GITHUB: &str = "github";
/// Extension des fichiers d'état (comme la v1.0).
pub const EXTENSION_ETAT: &str = "a1state";

/// Configurations proposées par le manifeste (0.1.5), dans l'ordre : la
/// première est celle du premier lancement.
/// Sous-dossier de l'Apple 1 dans « RDK librairies » (0.1.5).
pub const DOSSIER_BIBLIOTHEQUE: &str = "Apple 1";
pub const CONFIG_VERT: &str = "Apple 1 moniteur vert";
pub const CONFIG_GEN2: &str = "Apple 1 moniteur vert + couleur GEN2";
pub const CONFIG_PLAB: &str = "Apple 1 + P-LAB";

/// Dossier de la bibliothèque où l'utilisateur pose son image CodeTank.
pub const DOSSIER_PLAB: &str = "P-LAB";
/// Taille maximale de l'EEPROM CodeTank (v1.0 : 16 384 octets).
pub const CODETANK_MAX: usize = 16384;

/// L'Apple 1 vu par l'interface commune.
pub struct MachineApple1 {
    m: Apple1,
    dbg: Debugger,
    /// Contrat 1.1.0 : points d'arrêt reçus de l'interface.
    arrets: contrat_1_1::Arrets,
    /// Contrat 1.1.0 : (ligne du source, adresse) au dernier assemblage.
    lignes_asm: Vec<(usize, u16)>,
    marche: Marche,
    vitesse: Vitesse,
    /// Dossier du kit (réglages, exemples du paquet `Biblio/`).
    dossier: PathBuf,
    symboles: Symbols,
    depart: u16,
    /// Touches rémanentes du clavier dessiné.
    maj: bool,
    ctrl: bool,
    message: Option<String>,
    erreurs: Vec<String>,
    /// Dernier programme chargé par la bibliothèque (pour Play).
    dernier: Option<Program>,
    /// Plages du dernier programme lancé ou chargé, de l'éditeur ou de la
    /// bibliothèque (💾 Sauver, « Dernier programme » ; rdk-apple1#59).
    dernieres_plages: Vec<(u16, u16)>,
    /// Réglages des cartes et du BASIC (v1.0 : Préférences).
    opts: Options,
    /// Moniteur branché (Préférences de l'interface commune).
    moniteur: Moniteur,
    /// 0.1.5 : dossier de la bibliothèque de la machine (relu à chaque usage).
    bibliotheque: Box<dyn Fn() -> PathBuf>,
    /// Integer BASIC d'origine reconnu (pilote `rom-machine`, mode ROM réelle).
    basic_reel: Option<Vec<u8>>,
    mode_rom: ModeRom,
    /// Écran vintage : un tube par moniteur (rémanence).
    tube_mono: crt::Tube,
    tube_couleur: crt::Tube,
    /// Fenêtres de la machine et contexte egui (fourni par l'application).
    fenetres: fenetres::Fenetres,
    contexte: Arc<OnceLock<eframe::egui::Context>>,
    /// Chargement 📼 par la cassette en cours.
    chargement: Option<Chargement>,
    /// Son de la cassette (v1.0).
    son: cassette::Son,
    /// Réglages (`programs.json`) du dernier programme de la bibliothèque,
    /// vérifiés : lancement et BASIC nécessaire.
    plan: Option<v1::params::Plan>,
    /// Dernier fichier chargé ou lancé depuis la bibliothèque (fenêtre ⚙).
    dernier_chemin: Option<PathBuf>,
    /// Contrat 1.3.0 : volume de l'interface commune (`🔊` / `🔇` et
    /// réglage du groupe Cassette), de 0 à 1, appliqué en plus du volume de
    /// l'oscilloscope.
    volume_commun: f32,
    /// Contrat 1.4.0 : dossier de la bibliothèque donné par l'interface
    /// (remplace celui calculé par [`MachineApple1::avec_bibliotheque`]).
    dossier_biblio: Option<PathBuf>,
    /// Groupe Cassette : position de la bande arrêtée par `⏹` (secondes),
    /// pour que `▶` Lecture reprenne au même endroit.
    pause_bande: Option<f64>,
}

/// Programme en cours de lecture par l'ACI (v1.0 : `cassette_load`).
#[derive(Clone, Debug)]
struct Chargement {
    nom: String,
    /// Touches de lancement à la fin de la lecture (▶ Play).
    lancer: Option<String>,
    debut: f64,
    fin: Option<f64>,
    /// Octets attendus en mémoire à la fin de la bande.
    blocs: Arc<Vec<(u16, Vec<u8>)>>,
    /// La bande a été arrêtée puis relancée pendant la lecture : l'ACI a pu
    /// perdre des bits, la mémoire est vérifiée avant de lancer (#14).
    a_verifier: bool,
}

impl MachineApple1 {
    /// Apple 1 standard de la v1.0 : 8 Ko de RAM en `$0000` + `$E000`-`$FEFF`,
    /// ACI ; cartes GEN2 et P-LAB selon `apple1-rdk.cfg` (débranchées par défaut).
    pub fn new(dossier: PathBuf) -> Self {
        let mut m = Apple1::new(Config::default());
        m.board.recording = None;
        let opts = Options::lire(&dossier);
        let mut a = MachineApple1 {
            m,
            dbg: Debugger::default(),
            arrets: contrat_1_1::Arrets::default(),
            lignes_asm: Vec::new(),
            marche: Marche::Marche,
            vitesse: Vitesse::Reelle,
            dossier,
            symboles: symboles_de_base(),
            depart: 0xFF00,
            maj: false,
            ctrl: false,
            message: None,
            erreurs: Vec::new(),
            dernier: None,
            dernieres_plages: Vec::new(),
            opts,
            moniteur: Moniteur::Monochrome,
            bibliotheque: Box::new(PathBuf::new),
            basic_reel: None,
            mode_rom: ModeRom::Emulation,
            tube_mono: crt::Tube::default(),
            tube_couleur: crt::Tube::default(),
            fenetres: fenetres::Fenetres::default(),
            contexte: Arc::new(OnceLock::new()),
            chargement: None,
            son: cassette::Son::default(),
            plan: None,
            dernier_chemin: None,
            volume_commun: 1.0,
            dossier_biblio: None,
            pause_bande: None,
        };
        let biblio = a.dossier.join("Biblio");
        a.bibliotheque = Box::new(move || biblio.clone());
        a.opts.basic_g2 = true;
        a.appliquer_cartes();
        a
    }

    /// 0.1.5 : la bibliothèque de la machine est donnée par l'application
    /// (`Documents/RDK librairies/Apple 1`, relue dans les préférences
    /// communes). Par défaut (essais) : `<dossier du kit>/Biblio`.
    pub fn avec_bibliotheque(mut self, f: impl Fn() -> PathBuf + 'static) -> Self {
        self.bibliotheque = Box::new(f);
        self
    }

    /// Dossier de la bibliothèque de la machine.
    pub fn bibliotheque(&self) -> PathBuf {
        match &self.dossier_biblio {
            Some(d) => d.clone(),
            None => (self.bibliotheque)(),
        }
    }

    /// Dossier du kit (réglages `apple1-rdk.cfg`, ancienne bibliothèque `Biblio/`).
    pub fn dossier_kit(&self) -> &Path {
        &self.dossier
    }

    /// Contexte egui de l'application, à remplir par `OptionsLancement::preparer` :
    /// sans lui, les fenêtres de la machine ne s'ouvrent pas (essais).
    pub fn contexte(&self) -> Arc<OnceLock<eframe::egui::Context>> {
        self.contexte.clone()
    }

    /// Fenêtres de la machine (essais : savoir laquelle est ouverte).
    pub fn fenetres(&self) -> &fenetres::Fenetres {
        &self.fenetres
    }

    pub fn fenetres_mut(&mut self) -> &mut fenetres::Fenetres {
        &mut self.fenetres
    }

    /// Mode du BASIC (pilote `rom-machine`) : ROM réelle ou émulation.
    pub fn mode_rom(&self) -> ModeRom {
        self.mode_rom
    }

    /// Réglages de la machine (fenêtre « Écran », essais).
    pub fn options_mut(&mut self) -> &mut Options {
        &mut self.opts
    }

    /// Enregistre les réglages de la machine dans `apple1-rdk.cfg`.
    pub fn enregistrer_reglages(&mut self) {
        self.enregistrer_options();
    }

    /// Réglages en cours (cartes, BASIC).
    pub fn options(&self) -> &Options {
        &self.opts
    }

    fn enregistrer_options(&mut self) {
        if let Err(e) = self.opts.ecrire(&self.dossier) {
            let _ = self.erreur(format!(
                "{} : {e}",
                self.dossier.join(options::FICHIER).display()
            ));
        }
    }

    /// Accès au cœur de la v1.0 (tests, captures).
    pub fn coeur(&self) -> &Apple1 {
        &self.m
    }

    pub fn coeur_mut(&mut self) -> &mut Apple1 {
        &mut self.m
    }

    /// Texte de l'écran (lignes séparées par `\n`).
    pub fn texte_ecran(&self) -> String {
        self.m.screen_text()
    }

    /// Fait tourner la machine jusqu'à ce qu'elle attende une touche (tests).
    pub fn jusqua_attente(&mut self, cycles: u64) -> bool {
        self.m.run_until_idle(cycles)
    }

    /// Tape du texte au clavier (file de touches de la v1.0).
    pub fn taper(&mut self, texte: &str) {
        self.m.type_text(texte);
    }

    fn noter(&mut self, texte: impl Into<String>) {
        self.message = Some(texte.into());
    }

    fn erreur(&mut self, texte: impl Into<String>) -> ErreurPilote {
        let t = texte.into();
        self.erreurs.clear();
        self.erreurs.push(t.clone());
        ErreurPilote::Message(t)
    }

    /// Message de la barre d'état (fenêtres).
    pub fn informer(&mut self, texte: impl Into<String>, erreur: bool) {
        if erreur {
            let _ = self.erreur(texte);
        } else {
            self.erreurs.clear();
            self.noter(texte);
        }
    }
}
