//! Manifeste de l'Apple 1 (trait [`Machine`]) : identité, marche, boutons,
//! ROM, formats, configurations, fichiers d'état.

use super::basic::Facultative;
use crate::i18n::tr;
use crate::options::SourceCouleur;
use crate::{
    art, clavier, miniature, prom, syntaxe, trf, MachineApple1, BOUTON_ACCOLADES, BOUTON_ASCII,
    BOUTON_CHARGEMENT_CASSETTE, BOUTON_CODETANK, BOUTON_ECRAN_VINTAGE, BOUTON_EXEMPLES,
    BOUTON_GEN2, BOUTON_GEN2_50HZ, BOUTON_GITHUB, BOUTON_OSCILLOSCOPE, BOUTON_PLAB,
    BOUTON_PLAB_NMI, BOUTON_REGLAGES_ECRAN, BOUTON_REGLAGES_PROGRAMME, BOUTON_SAUVER,
    BOUTON_SOURCE, CONFIG_GEN2, CONFIG_PLAB, CONFIG_VERT, DOSSIER_BIBLIOTHEQUE, DOSSIER_PLAB,
    EXTENSION_ETAT, FICHIER_BASIC, JEU_ROM, TAILLE_BASIC, VARIABLE_BASIC, VERSION,
};
use apple1_core::machine::Config;
use apple1_core::Machine as Apple1;
use rdk_pilotes::configuration::ids;
use rdk_pilotes::pilotes::syntaxe::Syntaxe;
use rdk_pilotes::{
    BoutonPeripherique, ConfigurationMachine, DessinClavier, EcranAssistant, FormatFichier,
    GenreFormat, GenrePeripherique, JeuRom, Langage, Machine, Marche, Moniteur, PeripheriqueOffert,
    Resultat, RomAttendue, RomMachine, Vitesse,
};
use std::path::Path;
use std::time::Duration;

/// Facteur de vitesse accélérée.
const ACCELERATION: u64 = 20;

/// rdk-apple1#36 : ce qui fait la configuration matérielle d'un état.
fn cartes_et_ram(c: &Config) -> (bool, bool, bool, u32, bool) {
    (c.color_card, c.plab_card, c.plab_nmi, c.ram_kb, c.ram_e000)
}

impl Machine for MachineApple1 {
    fn machine_nom(&self) -> String {
        DOSSIER_BIBLIOTHEQUE.to_string()
    }
    /// Identifiant **stable**, déclaré (feuille de route, contrat § 5 règle
    /// 3) : il est enregistré dans les configurations des utilisateurs.
    fn machine_id(&self) -> String {
        "apple-1".to_string()
    }
    /// Titre de la 2.0 (rdk-apple1#26) : « Original Sin » est le nom de la
    /// v1.0, que l'utilisateur ne doit pas croire avoir lancée.
    fn machine_titre_fenetre(&self) -> String {
        format!("Retro Dev Kit Apple 1 {VERSION}")
    }
    fn machine_version(&self) -> String {
        VERSION.to_string()
    }
    fn machine_a_propos(&self) -> Vec<String> {
        vec![
            trf!("Retro Dev Kit Apple 1 {0} (Linux), sur RDK-Interface-Commune {1}.", VERSION, rdk_interface::VERSION),
            tr("Licence GPL-3.0. Machine reprise de la v1.0 « Original Sin » (crate apple1-core).").to_string(),
            tr("ROM fournies : Woz Monitor, ACI (Steve Wozniak, 1976) et générateur de caractères 2513, comme en v1.0.").to_string(),
            tr("BASIC : RDK G2 Basic intégré (clone « salle blanche » du kit, licence MIT), mode « Émulation », comme en v1.0. Le BASIC d'origine n'est pas fourni : posez votre copie integer_basic.bin dans RDK librairies/Apple 1/ROM/ pour le mode « ROM réelle ».").to_string(),
            tr("Cartes de la v1.0 : couleur GEN2 (Uncle Bernie) et graphique P-LAB (TMS9918A, CodeTank).").to_string(),
        ]
    }
    fn machine_reset(&mut self) {
        // RESET pendant une pause de la bande : l'ACI ne lit plus
        if self.pause_bande.is_some() {
            self.chargement = None;
        }
        self.m.reset();
        self.dbg.cont();
        self.marche = Marche::Marche;
    }
    fn machine_avancer(&mut self, duree: Duration) {
        // fenêtres de la machine (programmateur d'EPROM, Photo → ASCII…)
        if let Some(ctx) = self.contexte.get().cloned() {
            let mut f = std::mem::take(&mut self.fenetres);
            f.dessiner(&ctx, self);
            self.fenetres = f;
            if self.tube_mono.actif || self.tube_couleur.actif || self.opts.ecran.scintillement {
                ctx.request_repaint();
            }
        }
        if self.chargement.is_some() {
            self.suivre_chargement();
        }
        if self.marche != Marche::Marche {
            return;
        }
        let mut cycles = self
            .m
            .board
            .config
            .timing
            .secs_to_cycles(duree.as_secs_f64().min(0.1));
        if self.vitesse == Vitesse::Acceleree {
            cycles *= ACCELERATION;
        }
        self.mener(cycles);
        self.son_cassette();
    }
    fn machine_marche(&mut self, marche: Marche) {
        match marche {
            Marche::Marche => self.dbg.cont(),
            Marche::Pause | Marche::Arret => self.dbg.pause(),
        }
        self.marche = marche;
    }
    fn machine_vitesse(&mut self, vitesse: Vitesse) {
        self.vitesse = vitesse;
        // vitesse réelle : le terminal affiche ~60 caractères par seconde
        self.m.board.config.display_throttle = vitesse == Vitesse::Reelle;
    }
    fn machine_effacer_ecran(&mut self) {
        self.m.clear_screen();
    }
    fn manifeste_boutons_peripheriques(&self) -> Vec<BoutonPeripherique> {
        let bouton = |id: &str, icone: &str, libelle: &str, info_bulle: &str, actif: bool| {
            BoutonPeripherique {
                id: id.to_string(),
                icone: icone.to_string(),
                libelle: libelle.to_string(),
                info_bulle: info_bulle.to_string(),
                actif,
            }
        };
        let o = &self.opts;
        let mut v = vec![bouton(BOUTON_CHARGEMENT_CASSETTE, "📼", tr("Temps réel"), tr("Allumé : Charger et ▶ de la bibliothèque passent par la cassette, comme sur la vraie machine (RESET, C100R, lecture de l'ACI en temps réel). Éteint : chargement ⚡ rapide, directement en mémoire."), o.cassette)];
        v.push(bouton(BOUTON_SAUVER, "💾", tr("Sauver"), tr("Sauver une ou plusieurs plages de la mémoire : .woz (dump du Woz Monitor), cassette .wav / .aiff, .bin, .prg, Intel .hex ou .dump."), self.fenetres.sauver.ouvert));
        v.push(bouton(BOUTON_GEN2, "🌈", "GEN2", tr("Carte couleur GEN2 d'Uncle Bernie : LORES, HIRES, TEXTE et MIXED (commutateurs $C250-$C257), RAM $0000-$BFFF ; son image va au moniteur couleur."), o.gen2));
        v.push(bouton(BOUTON_PLAB, "🎮", "P-LAB", tr("Carte graphique P-LAB : TMS9918A en $CC00-$CC01 (Graphics I et II, Multicolor, Text, sprites) ; son image va au moniteur couleur."), o.plab));
        v.push(bouton(BOUTON_ECRAN_VINTAGE, "📺", tr("Vintage"), tr("Écran vintage : imitation d'un moniteur à tube des années 1970 : lignes de balayage, rémanence, halo, tube bombé."), o.ecran.actif));
        v.push(bouton(
            BOUTON_REGLAGES_ECRAN,
            "🔆",
            tr("Écran"),
            tr("Phosphore du moniteur (vert, blanc, ambre) et réglages de l'écran vintage."),
            self.fenetres.ecran,
        ));
        v.push(bouton(BOUTON_ASCII, "🎨", "ASCII", tr("Photo → ASCII : une photo (jpg, png) devient un art ASCII de 40 × 24 caractères, puis un programme BASIC ou 6502, une cassette ou un .txt du dossier Art ASCII."), self.fenetres.ascii.ouvert));
        v.push(bouton(BOUTON_OSCILLOSCOPE, "📈", tr("Oscilloscope"), tr("Oscilloscope de la cassette : le signal sous la tête, pendant la lecture ou l'écriture."), o.oscilloscope));
        v.push(bouton(BOUTON_REGLAGES_PROGRAMME, "⚙", tr("Réglages"), tr("Réglages par programme (v1.0) : plages, adresses, commande de lancement et BASIC du dernier programme de la bibliothèque, ou d'un autre ; rangés dans programs.json."), self.fenetres.reglages.ouvert));
        v.push(bouton(BOUTON_GITHUB, "🐙", "GitHub", tr("Projets GitHub : téléchargés dans le dossier GitHub de la bibliothèque, mis à jour, et « ▶ Tester le dernier build »."), self.fenetres.github.ouvert));
        v.push(bouton(BOUTON_EXEMPLES, "📥", tr("Exemples"), tr("Copie les exemples du kit (BASIC, assembleur, GEN2, P-LAB, art ASCII, cassette) dans votre bibliothèque, sans rien remplacer."), false));
        // boutons propres à une carte (P-LAB, puis GEN2) à la fin : la brancher
        // ou la débrancher ne déplace pas les boutons communs (interface
        // commune #115)
        if o.plab {
            v.push(bouton(
                BOUTON_PLAB_NMI,
                "⚡",
                "NMI",
                tr("P-LAB : cavalier NMI (interruption du VDP à chaque image)."),
                o.plab_nmi,
            ));
            v.push(bouton(BOUTON_CODETANK, "💾", tr("CodeTank"), tr("P-LAB : EEPROM CodeTank en $4000-$7FFF, lue dans le dossier P-LAB de la bibliothèque (votre image .bin ou .rom, 16 Ko au plus) ; second clic : la retirer."), self.m.board.config.codetank.is_some()));
        }
        if o.gen2 {
            v.push(bouton(
                BOUTON_GEN2_50HZ,
                "〰",
                tr("50 Hz"),
                tr("GEN2 : balayage 50 Hz (PAL) au lieu de 60 Hz (NTSC)."),
                o.gen2_50hz,
            ));
            v.push(bouton(BOUTON_ACCOLADES, "{}", tr("Accolades grasses"), tr("GEN2 : dessin des accolades du générateur de caractères (grasses par défaut, ou fines)."), o.accolades_grasses));
        }
        if o.gen2 && o.plab {
            v.push(bouton(BOUTON_SOURCE, "🖵", tr("Écran P-LAB"), tr("Les deux cartes sont branchées : le moniteur couleur montre la P-LAB (allumé) ou la GEN2 (éteint)."), o.source == SourceCouleur::Plab));
        }
        v
    }
    fn manifeste_basculer_peripherique(&mut self, id: &str) {
        self.basculer(id);
    }
    fn manifeste_dossiers_bibliotheque(&self) -> Vec<String> {
        vec![
            "Cassettes".to_string(),
            prom::DOSSIER.to_string(),
            "GEN2 COLOR".to_string(),
            DOSSIER_PLAB.to_string(),
            art::DOSSIER.to_string(),
        ]
    }
    // ----- 0.1.5 : bibliothèque, ROM, formats, configurations
    fn manifeste_dossier_bibliotheque(&self) -> String {
        DOSSIER_BIBLIOTHEQUE.to_string()
    }
    fn manifeste_roms(&self) -> Vec<JeuRom> {
        // Woz Monitor, ACI et 2513 sont intégrés : seul le BASIC d'origine
        // (non fourni) est cherché dans ROM/
        vec![JeuRom {
            id: JEU_ROM.into(),
            nom: tr("Integer BASIC d'origine (votre copie)").into(),
            roms: vec![RomAttendue::new(
                tr("Integer BASIC de l'Apple 1 ($E000-$EFFF)"),
                FICHIER_BASIC,
                TAILLE_BASIC,
            )
            .avec_variable(VARIABLE_BASIC)
            .facultative()],
        }]
    }
    fn pilote_rom_machine(&mut self) -> Option<&mut dyn RomMachine> {
        Some(self)
    }
    fn manifeste_formats(&self) -> Vec<FormatFichier> {
        vec![
            FormatFichier::new(
                "woz",
                tr("Dump du Woz Monitor (Apple 1, « 0300: A9 01 … »)"),
                GenreFormat::Memoire,
            ),
            FormatFichier::new(
                "txt",
                tr("Ancien dump Woz ou art ASCII (v1.0)"),
                GenreFormat::Memoire,
            )
            .lecture_seule(),
            FormatFichier::new(
                "inc",
                tr("Fichier d'inclusion assembleur (.include)"),
                GenreFormat::Texte,
            ),
            FormatFichier::new("mon", tr("Ancien dump Woz (v1.0)"), GenreFormat::Memoire)
                .lecture_seule(),
            FormatFichier::new(
                "apl",
                tr("Programme Apple 1 au format du Woz Monitor"),
                GenreFormat::Memoire,
            )
            .lecture_seule(),
            FormatFichier::new("wav", "Cassette ACI (WAV)", GenreFormat::Memoire).dans("Cassettes"),
            FormatFichier::new("aif", "Cassette ACI (AIFF)", GenreFormat::Memoire)
                .dans("Cassettes"),
            FormatFichier::new("aiff", "Cassette ACI (AIFF)", GenreFormat::Memoire)
                .dans("Cassettes"),
            FormatFichier::new(
                "bin",
                tr("Image binaire (BASIC d'origine en ROM/, CodeTank en P-LAB/)"),
                GenreFormat::Memoire,
            ),
            FormatFichier::new(
                "prg",
                tr("Binaire avec son adresse de chargement"),
                GenreFormat::Memoire,
            ),
            FormatFichier::new(
                "s",
                "Source assembleur 6502 (v1.0, ca65)",
                GenreFormat::Source(Langage::Assembleur),
            )
            .dans("Assembleur"),
            FormatFichier::new("png", "Photo convertie en art ASCII", GenreFormat::Memoire)
                .lecture_seule()
                .dans(art::DOSSIER),
            FormatFichier::new("jpg", "Photo convertie en art ASCII", GenreFormat::Memoire)
                .lecture_seule()
                .dans(art::DOSSIER),
            FormatFichier::new("jpeg", "Photo convertie en art ASCII", GenreFormat::Memoire)
                .lecture_seule()
                .dans(art::DOSSIER),
        ]
    }
    fn manifeste_peripheriques(&self) -> Vec<PeripheriqueOffert> {
        vec![
            PeripheriqueOffert::new(
                ids::MONITEUR_MONOCHROME,
                tr("Moniteur vert (terminal 40 × 24)"),
                GenrePeripherique::Moniteur(Moniteur::Monochrome),
                true,
            ),
            PeripheriqueOffert::new(
                ids::MONITEUR_COULEUR,
                tr("Moniteur couleur (GEN2 ou P-LAB)"),
                GenrePeripherique::Moniteur(Moniteur::Couleur),
                false,
            ),
            PeripheriqueOffert::new(
                BOUTON_GEN2,
                tr("Carte couleur GEN2"),
                GenrePeripherique::Bouton,
                false,
            ),
            PeripheriqueOffert::new(
                BOUTON_PLAB,
                tr("Carte graphique P-LAB"),
                GenrePeripherique::Bouton,
                false,
            ),
            PeripheriqueOffert::new(
                ids::CASSETTE,
                tr("Cassette (ACI)"),
                GenrePeripherique::Cassette,
                true,
            ),
        ]
    }
    fn manifeste_langages(&self) -> Vec<Langage> {
        vec![Langage::Basic, Langage::Assembleur]
    }
    fn manifeste_configurations(&self) -> Vec<ConfigurationMachine> {
        let c = |nom: &str, p: &[&str]| ConfigurationMachine {
            nom: nom.into(),
            machine: self.machine_id(),
            peripheriques: p.iter().map(|x| x.to_string()).collect(),
            langages: self.manifeste_langages(),
        };
        // la première est celle du premier lancement : écran vert, écran
        // couleur (carte GEN2) et clavier, comme le veut Wirehead
        // (rdk-apple1#17, point 4)
        vec![
            c(
                CONFIG_GEN2,
                &[
                    ids::MONITEUR_MONOCHROME,
                    ids::MONITEUR_COULEUR,
                    BOUTON_GEN2,
                    ids::CASSETTE,
                ],
            ),
            c(CONFIG_VERT, &[ids::MONITEUR_MONOCHROME, ids::CASSETTE]),
            c(
                CONFIG_PLAB,
                &[
                    ids::MONITEUR_MONOCHROME,
                    ids::MONITEUR_COULEUR,
                    BOUTON_PLAB,
                    ids::CASSETTE,
                ],
            ),
        ]
    }
    /// Contrat 1.2.0 : miniature de la configuration pour l'assistant de
    /// démarrage (dessin du kit, `miniature.rs`), d'après ses périphériques.
    fn manifeste_illustration(
        &self,
        configuration: &ConfigurationMachine,
    ) -> Option<rdk_pilotes::ImageVideo> {
        Some(miniature::dessiner(miniature::Contenu {
            moniteur_vert: configuration.a(ids::MONITEUR_MONOCHROME),
            moniteur_couleur: configuration.a(ids::MONITEUR_COULEUR),
            cassette: configuration.a(ids::CASSETTE),
            gen2: configuration.a(BOUTON_GEN2),
            plab: configuration.a(BOUTON_PLAB),
        }))
    }
    fn configuration_appliquer(&mut self, configuration: &ConfigurationMachine) {
        // les cartes suivent déjà la configuration (boutons du manifeste) ;
        // le moniteur couleur montre la carte de la configuration
        if configuration.a(BOUTON_GEN2) && !configuration.a(BOUTON_PLAB) {
            self.opts.source = SourceCouleur::Gen2;
        } else if configuration.a(BOUTON_PLAB) && !configuration.a(BOUTON_GEN2) {
            self.opts.source = SourceCouleur::Plab;
        }
        self.enregistrer_options();
        self.noter(trf!("configuration « {0} »", configuration.nom));
    }
    fn manifeste_ecrans_assistant(&self) -> [EcranAssistant; 2] {
        [
            EcranAssistant {
                titre: tr("Bienvenue dans le Retro Dev Kit Apple 1").to_string(),
                sous_titre: tr("Version 2.0, sur l'interface commune des Retro Dev Kits").to_string(),
                paragraphes: vec![
                    tr("L'Apple 1 (1976) : un 6502 à 1 MHz, 8 Ko de RAM (plus $E000-$FEFF pour le BASIC), un terminal de 40 × 24 caractères en majuscules, et le Woz Monitor en ROM.").to_string(),
                    tr("Au démarrage, le Woz Monitor affiche « \\ ». Tapez une adresse (FF00), une plage (FF00.FF0F), une écriture (300: A9 01) ou un lancement (300R).").to_string(),
                    tr("Écrivez en BASIC ou en assembleur 6502 dans l'éditeur, puis ▶ Lancer ; suivez le programme dans le débogueur, le Dump et le désassemblage.").to_string(),
                ],
            },
            EcranAssistant {
                titre: tr("Avant de commencer").to_string(),
                sous_titre: tr("ROM, BASIC, cartes et cassette").to_string(),
                paragraphes: vec![
                    tr("Le Woz Monitor, la ROM de l'ACI et le générateur de caractères 2513 sont fournis.").to_string(),
                    tr("BASIC : RDK G2 Basic, le clone de l'Integer BASIC du kit, est intégré et chargé en $E000 au premier lancement d'un programme BASIC (mode « Émulation »). Pour le BASIC d'origine (non fourni), copiez votre integer_basic.bin dans RDK librairies/Apple 1/ROM/ : reconnu, il libère le bouton « ROM réelle ».").to_string(),
                    tr("Configurations : « Apple 1 moniteur vert » (défaut), « Apple 1 moniteur vert + couleur GEN2 » (carte couleur d'Uncle Bernie) et « Apple 1 + P-LAB » (TMS9918A, NMI, CodeTank), dans la liste des configurations. Leur image va au moniteur couleur ; le terminal reste sur le moniteur vert.").to_string(),
                    tr("Cassette : la bibliothèque lit les fichiers WAV de l'ACI (⚡ rapide ou 📼 en temps réel) ; le bouton ⏺ Sortie ACI enregistre ce que la machine écrit (C100R puis début.finW).").to_string(),
                    tr("Comme en v1.0 : 🔆 Écran (phosphore vert, blanc ou ambre ; 📺 écran vintage), 🎨 Photo → ASCII, 💾 Sauver (.woz, .wav, Intel .hex…), programmateur d'EPROM (PROM), 📥 Exemples pour remplir votre bibliothèque.").to_string(),
                    tr("Cliquez sur l'écran pour envoyer le clavier de l'ordinateur à la machine, ou utilisez la fenêtre Clavier (QWERTY).").to_string(),
                ],
            },
        ]
    }
    // ----- 0.1.7 : état de la machine (menu 📸 État), fichiers .a1state de la v1.0
    fn etat_extension(&self) -> Option<String> {
        Some(EXTENSION_ETAT.into())
    }
    fn etat_enregistrer(&mut self, titre: &str) -> Resultat<Vec<u8>> {
        Ok(self.m.save_state(titre))
    }
    fn etat_charger(&mut self, octets: &[u8]) -> Resultat<String> {
        let (m, info) =
            Apple1::load_state(octets).map_err(|e| self.erreur(trf!("état illisible : {0}", e)))?;
        // rdk-apple1#36 : cartes et RAM de la machine avant le chargement
        // (celles de la configuration choisie), pour signaler un écart
        let avant = cartes_et_ram(&self.m.board.config);
        self.m = m;
        self.dbg.cont();
        self.chargement = None;
        self.plan = None;
        self.dernier = None;
        self.dernieres_plages.clear();
        self.marche = Marche::Marche;
        // les cartes et la RAM viennent de l'état : les boutons suivent
        let c = &self.m.board.config;
        self.opts.gen2 = c.color_card;
        self.opts.gen2_50hz = c.color_50hz;
        self.opts.plab = c.plab_card;
        self.opts.plab_nmi = c.plab_nmi;
        if self.opts.gen2 && !self.opts.plab {
            self.opts.source = SourceCouleur::Gen2;
        } else if self.opts.plab && !self.opts.gen2 {
            self.opts.source = SourceCouleur::Plab;
        }
        self.m.board.config.display_throttle = self.vitesse == Vitesse::Reelle;
        self.enregistrer_options();
        let mut m = trf!(
            "état « {0} » chargé (PC ${1})",
            info.title,
            format!("{:04X}", info.pc)
        );
        if cartes_et_ram(&self.m.board.config) != avant {
            m.push_str(" — ");
            m.push_str(tr("cartes ou RAM de l'état différentes de la configuration choisie : la machine ne correspond plus au nom affiché ; choisissez une configuration dans 🖥 pour y revenir"));
        }
        self.noter(m.clone());
        Ok(m)
    }
    /// Contrat 1.3.0 : le son de la cassette (lecture et écriture de l'ACI).
    fn manifeste_son(&self) -> bool {
        true
    }
    fn machine_volume(&mut self, volume: f32) {
        self.volume_commun = volume.clamp(0.0, 1.0);
    }
    /// Contrat 1.4.0 : la sortie ⏺ va dans `Cassettes/` de ce dossier.
    fn machine_dossier_bibliotheque(&mut self, dossier: &Path) {
        self.dossier_biblio = Some(dossier.to_path_buf());
    }
    fn machine_langue(&mut self, _langue: rdk_pilotes::Langue) {
        // les textes de la machine sont traduits à chaque image (crate::i18n)
        if let Some(ctx) = self.contexte.get() {
            ctx.request_repaint();
        }
    }

    fn manifeste_a_programmateur_prom(&self) -> bool {
        true
    }
    fn manifeste_ouvrir_programmateur_prom(&mut self) {
        // v1.0 : fenêtre « Programmateur d'EPROM » (minipro : lire, écrire,
        // vérifier) ; 2.0 : fichiers en Intel HEX (.hex), dossier PROM/
        self.fenetres.prom.ouvrir();
        if self.contexte.get().is_none() {
            // sans fenêtre (essais, ligne de commande) : image Intel HEX de $E000-$EFFF
            match self.exporter_prom(0xE000, 0xEFFF) {
                Ok(m) => self.noter(m),
                Err(e) => {
                    let _ = self.erreur(e);
                }
            }
        }
    }
    fn manifeste_clavier(&self) -> Option<DessinClavier> {
        Some(clavier::dessin())
    }
    fn manifeste_moniteurs(&self) -> Vec<Moniteur> {
        vec![Moniteur::Monochrome, Moniteur::Couleur]
    }
    fn manifeste_clavier_au_demarrage(&self) -> bool {
        true
    }
    fn pilotes_syntaxe(&self) -> Vec<Box<dyn Syntaxe>> {
        vec![
            Box::new(syntaxe::SyntaxeBasicApple1),
            Box::new(syntaxe::SyntaxeAsm6502),
        ]
    }
}
