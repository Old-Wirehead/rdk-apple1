//! État de la machine affiché par l'interface (pilote `machine-etat`).

use crate::i18n::tr;
use crate::{trf, MachineApple1};
use rdk_pilotes::pilotes::machine_etat::MachineEtatPilote;
use rdk_pilotes::{EtatMachine, Moniteur};

impl MachineEtatPilote for MachineApple1 {
    fn etat(&self) -> EtatMachine {
        let b = &self.m.board;
        let mut actifs = vec!["ACI".to_string()];
        if b.config.color_card {
            actifs.push("GEN2".to_string());
        }
        if b.config.plab_card {
            actifs.push("P-LAB".to_string());
        }
        if b.recording.is_some() {
            actifs.push(tr("⏺ enregistrement ACI").to_string());
        }
        let ko = (0..0xE0u16).filter(|p| b.is_ram(p << 8)).count() / 4;
        let basic = if self.g2_present() {
            tr("RDK G2 Basic").to_string()
        } else if self.basic_present() {
            tr("Integer BASIC").to_string()
        } else if self.opts.basic_g2 {
            tr("RDK G2 Basic (émulation, chargé au lancement)").to_string()
        } else {
            tr("Integer BASIC d'origine (ROM réelle, chargé au lancement)").to_string()
        };
        let mut complements = vec![
            ("PC".to_string(), format!("${:04X}", self.m.cpu.pc)),
            ("RAM".to_string(), trf!("{0} Ko + $E000-$FEFF", ko)),
            ("BASIC".to_string(), basic),
            (
                tr("Moniteur").to_string(),
                if self.moniteur == Moniteur::Couleur {
                    tr("couleur")
                } else {
                    tr("monochrome")
                }
                .to_string(),
            ),
        ];
        if b.config.color_card {
            complements.push((
                "GEN2".to_string(),
                trf!(
                    "{0} ({1} Hz)",
                    b.gen2.mode_name(),
                    if b.config.color_50hz { 50 } else { 60 }
                ),
            ));
        }
        if b.config.plab_card {
            let v = &b.vdp;
            let mut t = if v.display_on() {
                v.mode().name().to_string()
            } else {
                tr("écran éteint").to_string()
            };
            if b.config.plab_nmi {
                t.push_str(", NMI");
            }
            if let Some(ct) = &b.config.codetank {
                t.push_str(&trf!(", CodeTank {0} Ko", ct.len() / 1024));
            }
            complements.push(("P-LAB".to_string(), t));
        }
        if let Some(p) = &self.m.board.player {
            let now = self.m.board.now_secs();
            complements.push((
                tr("Cassette").to_string(),
                trf!(
                    "{0} {1}/{2} s",
                    p.name,
                    format!("{:.1}", p.position(now)),
                    format!("{:.1}", p.duration())
                ),
            ));
        }
        if let Some(c) = self
            .chargement
            .as_ref()
            .filter(|_| self.pause_bande.is_none())
        {
            complements.push(("📼".to_string(), trf!("lecture de {0}", c.nom)));
        }
        if self.opts.ecran.actif {
            complements.push((
                tr("Écran").to_string(),
                trf!(
                    "vintage, phosphore {0}",
                    self.opts.phosphore.nom().to_lowercase()
                ),
            ));
        }
        if let Some(m) = &self.message {
            complements.push((tr("Message").to_string(), m.clone()));
        }
        EtatMachine {
            marche: self.marche,
            vitesse: self.vitesse,
            erreurs: self.erreurs.clone(),
            peripheriques_actifs: actifs,
            complements,
        }
    }
}
