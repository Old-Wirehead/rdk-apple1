//! Cassette de l'ACI : lecture, enregistrement, chargement 📼, pilote
//! `cassette-machine` (le son et l'oscilloscope sont dans [`crate::cassette`]).

use crate::i18n::tr;
use crate::{cassette, trf, Chargement, MachineApple1, FREQUENCE_CASSETTE};
use apple1_core::program::Program;
use apple1_core::tape::TapePlayer;
use apple1_core::{program, tape};
use rdk_pilotes::pilotes::cassette_machine::CassetteMachine;
use rdk_pilotes::{CommandeCassette, Machine, Programme, Resultat, Vitesse};
use std::path::Path;
use std::sync::Arc;

impl MachineApple1 {
    /// v1.0 (`cassette_load`, mode 📼 du double-clic) : le programme va sur
    /// la cassette virtuelle (converti en signal ACI s'il n'en est pas un),
    /// RESET, `C100R` puis la commande de lecture de l'ACI ; la cassette défile
    /// en temps réel. Avec ▶, le programme est lancé à la fin de la lecture.
    pub(crate) fn charger_par_cassette(
        &mut self,
        programme: &Programme,
        p: Program,
        lancer: Option<String>,
    ) -> Resultat<()> {
        let bande = self.bande_de(programme, &p)?;
        self.assurer_ram(&p.blocks);
        self.retenir_plages(&p.blocks);
        self.m.board.player = Some(bande);
        self.pause_bande = None;
        let cmd = p.aci_read_command();
        self.machine_reset();
        self.m.run_cycles(20_000);
        self.m.type_text(&format!("C100R\r{cmd}\r"));
        if !Self::est_basic(&p) {
            if let Some((a, _)) = p.blocks.first() {
                self.depart = *a;
            }
        }
        self.chargement = Some(Chargement {
            nom: programme.nom.clone(),
            lancer,
            debut: self.m.board.now_secs(),
            fin: None,
            blocs: Arc::new(p.blocks.clone()),
            a_verifier: false,
        });
        self.dernier = Some(p);
        self.erreurs.clear();
        self.noter(trf!(
            "{0} : lecture de la cassette (C100R, {1})",
            programme.nom,
            cmd
        ));
        Ok(())
    }

    /// Bande de la cassette virtuelle pour un programme : le fichier WAV
    /// lui-même s'il est un signal ACI, sinon le programme converti.
    fn bande_de(&mut self, programme: &Programme, p: &Program) -> Resultat<TapePlayer> {
        if p.blocks.is_empty() {
            return Err(self.erreur(trf!("{0} : rien à charger", programme.nom)));
        }
        let wav = if program::kind_of(Path::new(&programme.nom), None) == program::Kind::Wav
            && !programme.octets.is_empty()
            && apple1_core::aciwav::import_wav_bytes(&programme.octets).is_ok()
        {
            programme.octets.clone()
        } else {
            let segs: Vec<(u16, &[u8])> =
                p.blocks.iter().map(|(a, d)| (*a, d.as_slice())).collect();
            let o = apple1_core::aciwav::ExportOptions {
                timing: self.m.board.config.timing,
                ..Default::default()
            };
            apple1_core::aciwav::export_wav_bytes(&segs, &o)
                .map_err(|e| self.erreur(trf!("{0} : {1}", programme.nom, e)))?
        };
        let audio = apple1_core::wav::parse_audio(&wav)
            .map_err(|e| self.erreur(trf!("{0} : {1}", programme.nom, e)))?;
        Ok(TapePlayer::from_samples(
            audio.best_channel(),
            audio.sample_rate,
            programme.nom.clone(),
        ))
    }

    /// Suit la lecture 📼 : quand la cassette est finie, le programme est en
    /// mémoire (et lancé pour ▶). v1.0 : `loading_tick`.
    pub(crate) fn suivre_chargement(&mut self) {
        // bande arrêtée par ⏹ : le chargement attend ▶ Lecture
        if self.pause_bande.is_some() {
            return;
        }
        let Some(c) = self.chargement.clone() else {
            return;
        };
        let maintenant = self.m.board.now_secs();
        let etat = self
            .m
            .board
            .player
            .as_ref()
            .map(|p| (p.started_at.is_some(), p.finished(maintenant)));
        match etat {
            None => {
                self.chargement = None;
                return;
            }
            Some((false, _)) if maintenant - c.debut > 20.0 => {
                self.chargement = None;
                let _ = self.erreur(trf!(
                    "{0} : l'ACI ne lit pas la cassette (tapez C100R puis la plage suivie de R)",
                    c.nom
                ));
                return;
            }
            Some((true, true)) if c.fin.is_none() => {
                if let Some(ch) = &mut self.chargement {
                    ch.fin = Some(maintenant);
                }
            }
            _ => {}
        }
        let fin = self.chargement.as_ref().and_then(|c| c.fin);
        if fin.map(|f| maintenant - f > 0.3).unwrap_or(false) {
            self.chargement = None;
            let bon = |(a, octets): &(u16, Vec<u8>)| {
                octets
                    .iter()
                    .enumerate()
                    .all(|(i, o)| self.m.board.peek(a.wrapping_add(i as u16)) == *o)
            };
            if c.a_verifier && !c.blocs.iter().all(bon) {
                let t = trf!(
                    "{0} : chargement échoué après l'arrêt de la cassette ; relancez-le depuis la Bibliothèque",
                    c.nom
                );
                let _ = self.erreur(t.clone());
                self.noter(t);
                return;
            }
            match c.lancer {
                Some(touches) => {
                    self.m.reset();
                    self.m.run_cycles(20_000);
                    self.m.type_text(&touches);
                    self.noter(trf!(
                        "{0} : chargé par la cassette, lancé ({1})",
                        c.nom,
                        touches.replace('\r', " ").trim()
                    ));
                }
                None => self.noter(trf!("{0} : chargé par la cassette", c.nom)),
            }
        }
    }

    /// Chargement 📼 en cours ?
    pub fn chargement_en_cours(&self) -> bool {
        self.chargement.is_some()
    }

    /// Son de la cassette : à appeler après chaque tranche d'émulation.
    pub(crate) fn son_cassette(&mut self) {
        let rapide = self.vitesse == Vitesse::Acceleree;
        self.son.avancer(
            &self.m.board,
            self.opts.son_cassette,
            rapide,
            self.opts.volume_cassette * self.volume_commun,
        );
    }

    /// Fenêtre « Oscilloscope » (quand la cassette avance).
    pub fn dessiner_oscilloscope(&mut self, ctx: &eframe::egui::Context) {
        if !self.opts.oscilloscope {
            return;
        }
        let r = cassette::ReglagesOscillo {
            son: &mut self.opts.son_cassette,
            volume: &mut self.opts.volume_cassette,
            rapide: self.vitesse == Vitesse::Acceleree,
            sans_carte: self.son.sans_carte(),
        };
        let (ouverte, change) = cassette::fenetre(ctx, &self.m.board, r);
        if !ouverte {
            self.opts.oscilloscope = false;
        }
        if change || !ouverte {
            self.enregistrer_options();
        }
    }

    /// Démarre ou arrête l'enregistrement de la sortie ACI ; à l'arrêt, le
    /// signal est écrit dans `Cassettes/` de la bibliothèque (fichier WAV).
    fn basculer_enregistrement(&mut self) -> Resultat<String> {
        if self.m.board.recording.is_none() {
            self.m.board.recording = Some(Vec::new());
            let m = tr("enregistrement de la sortie ACI : tapez C100R puis début.finW").to_string();
            self.noter(m.clone());
            return Ok(m);
        }
        let ech = self.cassette_sortie();
        self.m.board.recording = None;
        let dossier = self.bibliotheque().join("Cassettes");
        // rdk-apple1#35 : date lisible à l'heure locale, comme les états
        let fichier = dossier.join(format!(
            "sortie-aci-{}.wav",
            rdk_interface::app::horodatage_local()
        ));
        let octets = apple1_core::wav::encode_wav(
            &ech,
            FREQUENCE_CASSETTE,
            16,
            Some(tr("Retro Dev Kit Apple 1 2.0")),
        );
        match std::fs::create_dir_all(&dossier).and_then(|_| std::fs::write(&fichier, octets)) {
            Ok(()) => {
                let m = trf!("cassette écrite : {0}", fichier.display());
                self.noter(m.clone());
                Ok(m)
            }
            Err(e) => Err(self.erreur(trf!("{0} : {1}", fichier.display(), e))),
        }
    }

    /// Groupe Cassette (contrat 1.3.0) : un bouton de la barre d'icônes.
    fn commande_cassette(
        &mut self,
        commande: CommandeCassette,
        programme: Option<&Programme>,
    ) -> Resultat<String> {
        let maintenant = self.m.board.now_secs();
        let m = match commande {
            CommandeCassette::Inserer => {
                let Some(programme) = programme else {
                    return Err(self.erreur(tr(
                        "Insérer : choisissez d'abord une cassette dans la Bibliothèque",
                    )));
                };
                if !Self::chargeable(programme) {
                    return Err(self.erreur(trf!(
                        "{0} : ni une cassette ni un programme à mettre sur la bande",
                        programme.nom
                    )));
                }
                let p = self.programme_de(programme)?;
                let mut bande = self.bande_de(programme, &p)?;
                bande.autostart = false;
                let duree = bande.duration();
                self.m.board.player = Some(bande);
                self.pause_bande = None;
                self.chargement = None;
                self.assurer_ram(&p.blocks);
                trf!(
                    "{0} insérée ({1} s) : tapez C100R puis {2}, puis ▶ Lecture",
                    programme.nom,
                    format!("{duree:.1}"),
                    p.aci_read_command()
                )
            }
            CommandeCassette::Lecture => {
                let pause = self.pause_bande.take();
                let Some(b) = self.m.board.player.as_mut() else {
                    return Err(self.erreur(tr("aucune cassette : 📼 Insérer d'abord (fichier choisi dans la Bibliothèque)")));
                };
                if b.started_at.is_some() {
                    tr("la cassette est déjà en lecture").to_string()
                } else {
                    match pause {
                        // reprise au même endroit : la tête garde sa place
                        Some(t) => b.started_at = Some(maintenant - t),
                        None => b.start(maintenant),
                    }
                    trf!("lecture de la cassette « {0} »", b.name.clone())
                }
            }
            CommandeCassette::Stop => {
                if self.m.board.recording.is_some() {
                    return self.basculer_enregistrement();
                }
                let Some(b) = self.m.board.player.as_mut() else {
                    return Ok(tr("aucune cassette dans le lecteur").to_string());
                };
                b.autostart = false;
                if b.started_at.is_some() {
                    let t = b.position(maintenant);
                    b.started_at = None;
                    self.pause_bande = Some(t);
                    if let Some(c) = &mut self.chargement {
                        c.a_verifier = true;
                    }
                    trf!("cassette arrêtée à {0} s", format!("{t:.1}"))
                } else {
                    tr("la cassette est déjà arrêtée").to_string()
                }
            }
            CommandeCassette::Rembobiner => {
                let Some(b) = self.m.board.player.as_mut() else {
                    return Ok(tr("aucune cassette dans le lecteur").to_string());
                };
                b.rewind();
                b.autostart = false;
                self.pause_bande = None;
                self.chargement = None;
                tr("cassette rembobinée : ▶ Lecture pour la relire").to_string()
            }
            CommandeCassette::Enregistrer => {
                if self.m.board.recording.is_some() {
                    tr("enregistrement déjà en cours : ⏹ Stop écrit la cassette dans la bibliothèque").to_string()
                } else {
                    self.basculer_enregistrement()?
                }
            }
            CommandeCassette::Ejecter => {
                let mut m = String::new();
                if self.m.board.recording.is_some() {
                    m = self.basculer_enregistrement()?;
                    m.push_str(" ; ");
                }
                self.m.board.player = None;
                self.pause_bande = None;
                self.chargement = None;
                m.push_str(tr("cassette éjectée"));
                m
            }
        };
        self.noter(m.clone());
        Ok(m)
    }
}

impl CassetteMachine for MachineApple1 {
    /// Contrat 1.3.0 : les six boutons du groupe Cassette (lecteur de l'ACI).
    fn cassette_commandes(&self) -> Vec<CommandeCassette> {
        vec![
            CommandeCassette::Inserer,
            CommandeCassette::Lecture,
            CommandeCassette::Stop,
            CommandeCassette::Rembobiner,
            CommandeCassette::Enregistrer,
            CommandeCassette::Ejecter,
        ]
    }
    fn cassette_commande(
        &mut self,
        commande: CommandeCassette,
        programme: Option<&Programme>,
    ) -> Resultat<String> {
        self.commande_cassette(commande, programme)
    }
    fn cassette_entree(&mut self, echantillons: &[f32]) {
        self.m.board.player = Some(TapePlayer::from_samples(
            echantillons,
            FREQUENCE_CASSETTE,
            "cassette",
        ));
        self.noter(tr("cassette insérée : tapez C100R puis début.finR"));
    }
    fn cassette_sortie(&mut self) -> Vec<f32> {
        let Some(r) = self.m.board.recording.as_mut() else {
            return Vec::new();
        };
        let cycles = std::mem::take(r);
        if cycles.is_empty() {
            return Vec::new();
        }
        let t = self.m.board.config.timing;
        let bascules: Vec<f64> = cycles.iter().map(|c| t.cycles_to_secs(*c)).collect();
        tape::render_toggles(
            &bascules,
            &tape::RenderOptions {
                sample_rate: FREQUENCE_CASSETTE,
                ..tape::RenderOptions::default()
            },
        )
    }
}

/// Contrats 1.3.0 et 1.4.0 de l'interface commune (RDK-Interface-Commune
/// n° 78 à 84) : groupe Cassette, son, `📼` et adresse de lancement de la
/// Bibliothèque, dossier de la bibliothèque.
#[cfg(test)]
mod tests_contrat_1_4 {
    use super::*;
    use rdk_pilotes::pilotes::biblio_memoire::BiblioMemoire;
    use std::path::PathBuf;

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("apple1-rdk-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn hexa() -> Programme {
        Programme {
            nom: "essai.hex".into(),
            octets: b"0300: A9 C1 20 EF FF 4C 1F FF\n".to_vec(),
            chemin: None,
        }
    }

    #[test]
    fn six_boutons_et_son() {
        let m = MachineApple1::new(std::env::temp_dir());
        assert_eq!(m.cassette_commandes().len(), 6);
        assert!(m.manifeste_son());
    }

    #[test]
    fn volume_commun_borne() {
        let mut m = MachineApple1::new(std::env::temp_dir());
        m.machine_volume(0.4);
        assert_eq!(m.volume_commun, 0.4);
        m.machine_volume(3.0);
        assert_eq!(m.volume_commun, 1.0);
        m.machine_volume(-1.0);
        assert_eq!(m.volume_commun, 0.0);
    }

    #[test]
    fn inserer_lire_arreter_reprendre_ejecter() {
        let mut m = MachineApple1::new(std::env::temp_dir());
        assert!(m
            .cassette_commande(CommandeCassette::Lecture, None)
            .is_err());
        assert!(m
            .cassette_commande(CommandeCassette::Inserer, None)
            .is_err());
        let msg = m
            .cassette_commande(CommandeCassette::Inserer, Some(&hexa()))
            .unwrap();
        assert!(msg.contains("C100R") && msg.contains("0300.0307R"), "{msg}");
        let b = m.m.board.player.as_ref().unwrap();
        assert!(!b.autostart && b.started_at.is_none());
        m.cassette_commande(CommandeCassette::Lecture, None)
            .unwrap();
        assert!(m.m.board.player.as_ref().unwrap().started_at.is_some());
        m.m.run_cycles(1_000_000);
        let avant =
            m.m.board
                .player
                .as_ref()
                .unwrap()
                .position(m.m.board.now_secs());
        let msg = m.cassette_commande(CommandeCassette::Stop, None).unwrap();
        assert!(msg.contains("arrêtée"), "{msg}");
        assert!(m.m.board.player.as_ref().unwrap().started_at.is_none());
        m.m.run_cycles(1_000_000);
        m.cassette_commande(CommandeCassette::Lecture, None)
            .unwrap();
        let apres =
            m.m.board
                .player
                .as_ref()
                .unwrap()
                .position(m.m.board.now_secs());
        assert!(
            (apres - avant).abs() < 0.01,
            "reprise à {apres} s au lieu de {avant} s"
        );
        m.cassette_commande(CommandeCassette::Rembobiner, None)
            .unwrap();
        assert!(m.m.board.player.as_ref().unwrap().started_at.is_none());
        m.cassette_commande(CommandeCassette::Ejecter, None)
            .unwrap();
        assert!(m.m.board.player.is_none());
    }

    #[test]
    fn enregistrer_puis_stop_ecrit_dans_la_bibliotheque_donnee() {
        let d = dossier("enregistrer");
        let mut m = MachineApple1::new(std::env::temp_dir());
        m.machine_dossier_bibliotheque(&d);
        assert_eq!(m.bibliotheque(), d);
        m.cassette_commande(CommandeCassette::Enregistrer, None)
            .unwrap();
        assert!(m.m.board.recording.is_some());
        m.taper("C100R\r300.307W\r");
        m.m.run_cycles(4_000_000);
        let msg = m.cassette_commande(CommandeCassette::Stop, None).unwrap();
        assert!(m.m.board.recording.is_none());
        let wav: Vec<_> = std::fs::read_dir(d.join("Cassettes")).unwrap().collect();
        assert_eq!(wav.len(), 1, "{msg}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn cassette_possible_selon_le_fichier() {
        let m = MachineApple1::new(std::env::temp_dir());
        assert!(m.par_cassette_possible(&hexa()));
        let bas = Programme {
            nom: "jeu.bas".into(),
            octets: b"10 PRINT 1\n".to_vec(),
            chemin: None,
        };
        assert!(!m.par_cassette_possible(&bas));
        let png = Programme {
            nom: "photo.png".into(),
            octets: vec![0x89, b'P'],
            chemin: None,
        };
        assert!(!m.par_cassette_possible(&png));
    }

    #[test]
    fn jouer_par_cassette_tape_la_commande_de_l_aci() {
        let mut m = MachineApple1::new(std::env::temp_dir());
        let msg = m.jouer_par_cassette(&hexa()).unwrap();
        assert!(msg.contains("C100R"), "{msg}");
        assert!(m.chargement_en_cours());
    }

    #[test]
    fn executer_a_l_adresse_reglee() {
        let mut m = MachineApple1::new(std::env::temp_dir());
        m.charger(&hexa()).unwrap();
        m.executer_a(&hexa(), 0x0300).unwrap();
        assert_eq!(m.depart, 0x0300);
        assert!(m.executer_a(&hexa(), 0x1_0000).is_err());
    }
}
