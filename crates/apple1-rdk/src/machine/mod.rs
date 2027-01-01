//! Les pilotes de l'Apple 1, un fichier par sujet.
//!
//! [`MachineApple1`] et ses champs sont dans `lib.rs` ; chaque fichier de ce
//! dossier ajoute ses méthodes et les pilotes de l'interface commune qui s'y
//! rapportent. Ici : les pilotes vides.

pub(crate) mod bande;
pub(crate) mod basic;
pub(crate) mod bibliotheque;
pub(crate) mod cartes;
pub(crate) mod debogueur;
pub(crate) mod editeur;
pub(crate) mod etat;
pub(crate) mod manifeste;
pub(crate) mod memoire;
pub(crate) mod moniteurs;
pub(crate) mod touches;

use crate::MachineApple1;
use rdk_pilotes::pilotes::joystick_machine::JoystickMachine;
use rdk_pilotes::pilotes::machine_imprimante::MachineImprimante;
use rdk_pilotes::pilotes::port_parallele::PortParallele;
use rdk_pilotes::pilotes::port_serie::PortSerie;
use rdk_pilotes::pilotes::souris_machine::SourisMachine;
use rdk_pilotes::pilotes::video_analogique::VideoAnalogique;

// ----- pilotes vides : l'Apple 1 n'a ni souris, ni joystick, ni imprimante,
// ni ports, ni signal analogique émulé.
impl SourisMachine for MachineApple1 {}
impl JoystickMachine for MachineApple1 {}
impl MachineImprimante for MachineApple1 {}
impl PortParallele for MachineApple1 {}
impl PortSerie for MachineApple1 {}
impl VideoAnalogique for MachineApple1 {}
