//! Éditeur : ▶ Lancer et ⬇ RAM, assemblage des sources 6502.

use super::debogueur::symboles_de_base;
use crate::i18n::tr;
use crate::{contrat_1_1, trf, MachineApple1};
use apple1_core::{asm6502, debug};
use rdk_pilotes::pilotes::editeur_machine::EditeurMachine;
use rdk_pilotes::pilotes::editeur_memoire::EditeurMemoire;
use rdk_pilotes::{DocumentEditeur, Langage, Machine, Marche, Resultat};

impl MachineApple1 {
    /// RESET puis touches tapées au prompt du Woz Monitor.
    pub(crate) fn reset_et_taper(&mut self, touches: &str) {
        self.machine_reset();
        self.m.run_cycles(20_000);
        self.m.type_text(touches);
    }

    fn assembler(&mut self, doc: &DocumentEditeur) -> Resultat<asm6502::Assembly> {
        match asm6502::assemble_text(&doc.texte, doc.chemin.as_deref(), &[]) {
            // v1.0 (`as_empty`) : rien à assembler, rien à lancer
            // (rdk-apple1#17, point 2)
            Ok(a) if a.bytes.is_empty() => Err(self.erreur(tr("aucune instruction à assembler"))),
            Ok(a) => {
                self.symboles = symboles_de_base();
                self.symboles.extend(debug::symbols_from(&a.symbols));
                self.depart = a.origin;
                // contrat 1.1.0 : les lignes du source ont une adresse
                self.lignes_asm = contrat_1_1::adresses_des_lignes(&a);
                self.appliquer_arrets();
                Ok(a)
            }
            Err(e) => {
                let n = e.len();
                let premiere = e.first().map(|x| x.to_string()).unwrap_or_default();
                Err(self.erreur(trf!("{0} erreur(s) d'assemblage ; {1}", n, premiere)))
            }
        }
    }

    /// Lance un listing (BASIC) ou un source 6502 sans passer par l'éditeur
    /// (outil Photo → ASCII).
    pub fn lancer_source(&mut self, langage: Langage, texte: &str) -> Resultat<String> {
        self.editeur_lancer(&DocumentEditeur {
            titre: tr("Photo → ASCII").into(),
            chemin: None,
            langage,
            texte: texte.into(),
        })
    }
}

impl EditeurMachine for MachineApple1 {
    fn editeur_lancer(&mut self, document: &DocumentEditeur) -> Resultat<String> {
        match document.langage {
            Langage::Basic => self.taper_basic(&document.texte, true),
            Langage::Assembleur => {
                let a = self.assembler(document)?;
                self.reset_et_taper("");
                self.ranger(&[(a.origin, a.bytes.clone())])?;
                self.m.type_text(&format!("{}\r", a.run_command()));
                self.erreurs.clear();
                Ok(trf!(
                    "{0} octets assemblés en ${1}, {2}",
                    a.bytes.len(),
                    format!("{:04X}", a.origin),
                    a.run_command()
                ))
            }
            _ => Err(self.erreur(tr(
                "l'Apple 1 lance du BASIC (.bas) ou de l'assembleur 6502 (.asm)",
            ))),
        }
    }
    fn editeur_pause(&mut self) -> Resultat<()> {
        self.machine_marche(if self.marche == Marche::Pause {
            Marche::Marche
        } else {
            Marche::Pause
        });
        Ok(())
    }
    fn editeur_arreter(&mut self) -> Resultat<()> {
        // l'Apple 1 n'a pas de BREAK : RESET ramène au Woz Monitor
        self.machine_reset();
        Ok(())
    }
    /// Contrat 1.1.0 (issue 24 de l'interface) : routines de la ROM.
    fn editeur_routines_rom(&self) -> Vec<rdk_pilotes::RoutineRom> {
        contrat_1_1::routines_rom()
    }
}

impl EditeurMemoire for MachineApple1 {
    fn injection_possible(&self, langage: &Langage) -> bool {
        matches!(langage, Langage::Basic | Langage::Assembleur)
    }
    fn injecter(&mut self, document: &DocumentEditeur) -> Resultat<String> {
        match document.langage {
            Langage::Basic => self.taper_basic(&document.texte, false),
            Langage::Assembleur => {
                let a = self.assembler(document)?;
                self.ranger(&[(a.origin, a.bytes.clone())])?;
                self.erreurs.clear();
                Ok(trf!(
                    "{0} octets rangés en ${1} ; tapez {2}",
                    a.bytes.len(),
                    format!("{:04X}", a.origin),
                    a.run_command()
                ))
            }
            _ => Err(self.erreur(tr("seuls le BASIC et l'assembleur 6502 vont en mémoire"))),
        }
    }
}
