use crate::say::{obj, say, text, Lang, Word as W};
use eravon_literals::json::Out;

const NONE: Option<W> = None;

const SAID: &[(&str, W, Option<W>)] = &[
    ("E_CHAIN_TRANSPORT", W::ErrECHAINTRANSPORT, Some(W::ErrECHAINTRANSPORTNext)),
    ("E_CHAIN_ENDPOINT", W::ErrECHAINENDPOINT, Some(W::ErrECHAINTRANSPORTNext)),
    ("E_CHAIN_DISAGREE", W::ErrECHAINDISAGREE, Some(W::ErrECHAINDISAGREENext)),
    ("E_CHAIN_UNREAD", W::ErrECHAINUNREAD, Some(W::ErrECHAINUNREADNext)),
    ("E_CHAIN_WRONG", W::ErrECHAINWRONG, Some(W::ErrECHAINWRONGNext)),
    ("E_CHAIN_EXECUTION", W::ErrECHAINEXECUTION, Some(W::ErrECHAINEXECUTIONNext)),
    ("E_CHAIN_LOG_INDEX", W::ErrECHAINUNREAD, Some(W::ErrECHAINUNREADNext)),
    ("E_WEB_NO_NODE", W::ErrEP4NOENDPOINT, NONE),
    ("E_LINK_UNPOSTED", W::ErrELINKUNPOSTED, Some(W::ErrELINKUNPOSTEDNext)),
    ("E_LINK_OTHER_CHAIN", W::ErrELINKOTHERCHAIN, Some(W::ErrELINKOTHERCHAINNext)),
    ("E_A1_REVOKED", W::ErrEA1REVOKED, Some(W::ErrEA1REVOKEDNext)),
    ("E_A1_PAST_LISTING", W::ErrEA1PASTLISTING, Some(W::ErrEA1PASTLISTINGNext)),
    ("E_A1_PAST_CONTRACT", W::ErrEA1PASTCONTRACT, Some(W::ErrEA1PASTCONTRACTNext)),
    ("E_A1_CODEHASH", W::ErrEA1CODEHASH, Some(W::ErrEA1CODEHASHNext)),
    ("E_A1_ABI", W::ErrEA1ABI, Some(W::ErrEA1ABINext)),
    ("E_ACT_JUDGE_NONE", W::ErrEACTJUDGENONE, NONE),
    ("E_ACT_JUDGE_PAUSED", W::ErrEACTJUDGEPAUSED, Some(W::ErrEACTJUDGEPAUSEDNext)),
    ("E_ACT_JUDGE_AMANAH", W::ErrEACTJUDGEAMANAH, NONE),
    ("E_ACT_JUDGE_LINEAGE", W::ErrEACTJUDGELINEAGE, NONE),
    ("E_ACT_JUDGE_MISMATCH", W::ErrEACTJUDGEMISMATCH, NONE),
    ("E_ACT_AMANAH_DISCARDED", W::ErrEACTAMANAHDISCARDED, NONE),
    ("E_ACT_GUILD_AMANAH", W::ErrEACTGUILDAMANAH, NONE),
    ("E_ACT_GUILD_TRACK", W::ErrEACTGUILDTRACK, Some(W::ErrEACTGUILDTRACKNext)),
    ("E_ACT_GAS", W::ErrEACTGAS, Some(W::ErrEACTGASNext)),
    ("E_ACT_LEDGER_BROKEN", W::ErrEACTLEDGERBROKEN, NONE),
    ("E_ACT_LEDGER_UNDECIDED", W::ErrEACTLEDGERUNDECIDED, Some(W::ErrEACTLEDGERUNDECIDEDNext)),
    ("E_ACT_QUOTE", W::ErrEACTQUOTE, Some(W::ErrEACTQUOTENext)),
    ("E_ACT_NO_QUOTE", W::ErrEACTNOQUOTE, NONE),
    ("E_ACT_BAD_QUOTE", W::ErrEACTBADQUOTE, NONE),
    ("E_POOL_BOOK_UNREAD", W::ErrEPOOLBOOKUNREAD, NONE),
    ("E_POOL_NO_PANEL", W::ErrEPOOLNOPANEL, Some(W::ErrEPOOLNOPANELNext)),
    ("E_POOL_PANEL_EXPIRED", W::ErrEPOOLPANELEXPIRED, NONE),
    ("E_POOL_PANEL_EMPTY", W::ErrEPOOLPANELEMPTY, NONE),
    ("E_POOL_PANEL_HASH", W::ErrEPOOLPANELHASH, NONE),
    ("E_POOL_PANEL_WORD", W::ErrEPOOLPANELWORD, NONE),
    ("E_POOL_NO_GUILD_TERMS", W::ErrEPOOLNOGUILDTERMS, Some(W::ErrEPOOLNOGUILDTERMSNext)),
    ("E_POOL_TERMS_DIGEST", W::ErrEPOOLTERMSDIGEST, NONE),
    ("E_POOL_ROSTER", W::ErrEPOOLROSTER, NONE),
    ("E_POOL_ROSTER_EMPTY", W::ErrEPOOLROSTEREMPTY, NONE),
    ("E_POOL_PACE", W::ErrEPOOLPACE, NONE),
    ("E_POOL_NO_LANE", W::ErrEPOOLNOLANE, NONE),
    ("E_POOL_NO_QUOTE", W::ErrEPOOLNOQUOTE, NONE),
    ("E_P3_EXPIRED", W::ErrEP3EXPIRED, Some(W::ErrEP3EXPIREDNext)),
    ("E_P3_OFFER_RETIRED", W::ErrEP3OFFERRETIRED, Some(W::ErrEP3OFFERRETIREDNext)),
    ("E_P3_OPEN_BY_PINNED", W::ErrEP3OPENBYPINNED, Some(W::ErrEP3OPENBYPINNEDNext)),
    ("E_P3_QUOTE", W::ErrEP3QUOTE, Some(W::ErrEP3QUOTENext)),
    ("E_P3_SERIES_PREV", W::ErrEP3SERIESPREV, Some(W::ErrEP3SERIESPREVNext)),
    ("E_P3_SERIES_SAME", W::ErrEP3SERIESSAME, Some(W::ErrEP3SERIESSAMENext)),
    ("E_P3_STANDARD_CHAIN", W::ErrEP3STANDARDCHAIN, Some(W::ErrEP3STANDARDCHAINNext)),
    ("E_P3_STANDARD_LOGIC", W::ErrEP3STANDARDLOGIC, Some(W::ErrEP3STANDARDLOGICNext)),
    ("E_P3_STANDARD_NO_CODE", W::ErrEP3STANDARDNOCODE, NONE),
    ("E_P3_PRICE_STALE", W::PlPriceStale, NONE),
    ("E_P3_JUDGE_PARTY", W::PlParty, NONE),
    ("E_P3_OVER_CAP", W::PlOverCap, NONE),
    ("UNPLACED", W::ErrUNPLACED, Some(W::ErrUNPLACEDNext)),
    ("SELLER_KEY_RETIRED", W::ErrSELLERKEYRETIRED, Some(W::ErrSELLERKEYRETIREDNext)),
    ("E_FOLLOW_UNREAD", W::ErrEFOLLOWUNREAD, Some(W::ErrEFOLLOWUNREADNext)),
    ("E_GL_CHAIN", W::ErrEGLCHAIN, Some(W::ErrEGLCHAINNext)),
    ("E_GL_LOW", W::ErrEGLLOW, Some(W::ErrEGLLOWNext)),
    ("E_GL_FEE", W::ErrEGLFEE, Some(W::ErrEGLFEENext)),
    ("E_GL_CHECK", W::ErrEGLCHECK, Some(W::ErrEGLCHECKNext)),
    ("E_GL_PERMIT", W::ErrEGLPERMIT, Some(W::ErrEGLPERMITNext)),
    ("E_GL_CODE", W::ErrEGLCODE, Some(W::ErrEGLCODENext)),
    ("E_GL_UID", W::ErrEGLUID, Some(W::ErrEGLUIDNext)),
    ("E_GL_REFUSED", W::ErrEGLREFUSED, Some(W::ErrEGLREFUSEDNext)),
    ("E_GL_DOWN", W::ErrEGLDOWN, Some(W::ErrEGLDOWNNext)),
    ("E_AHEAD_SMALL", W::ErrEAHEADSMALL, Some(W::ErrEAHEADSMALLNext)),
    ("E_AHEAD_MOVED", W::ErrEAHEADMOVED, Some(W::ErrEAHEADMOVEDNext)),
    ("E_AHEAD_EXPIRED", W::ErrEAHEADEXPIRED, Some(W::ErrEAHEADEXPIREDNext)),
    ("E_AHEAD_LEFT", W::ErrEAHEADLEFT, Some(W::ErrEAHEADLEFTNext)),
    ("E_AHEAD_UNDER", W::ErrEAHEADUNDER, Some(W::ErrEAHEADUNDERNext)),
    ("E_DISPUTE_LIST", W::ErrEDISPUTELIST, Some(W::ErrEDISPUTELISTNext)),
    ("E_P6_SETTLE_UNPOSTED", W::ErrEP6SETTLEUNPOSTED, Some(W::ErrEP6SETTLEUNPOSTEDNext)),
    ("E_V_STATE", W::ErrEVSTATE, Some(W::ErrEVSTATENext)),
    ("E_V_PRECHECK", W::ErrEVPRECHECK, Some(W::ErrEVPRECHECKNext)),
    ("E_V_DOWN", W::ErrEVDOWN, NONE),
    ("E_CANCEL_OPENED", W::ErrECANCELOPENED, Some(W::ErrECANCELOPENEDNext)),
    ("E_V_REVERTED", W::ErrEVREVERTED, Some(W::ErrEVREVERTEDNext)),
    ("E_V_UNCONFIRMED", W::ErrEVUNCONFIRMED, Some(W::ErrEVUNCONFIRMEDNext)),
    ("E_V_SENT_VOID", W::ErrEVSENTVOID, Some(W::ErrEVSENTVOIDNext)),
    ("E_SEND_REFUSED", W::ErrESENDREFUSED, Some(W::ErrESENDREFUSEDNext)),
    ("E_SEND_BUSY", W::ErrESENDBUSY, Some(W::ErrESENDBUSYNext)),
    ("E_SEND_IN_THE_WAY", W::ErrESENDINTHEWAY, Some(W::ErrESENDINTHEWAYNext)),
    ("E_NONCE_GAP", W::ErrENONCEGAP, Some(W::ErrENONCEGAPNext)),
    ("E_UNREACHABLE", W::ErrEUNREACHABLE, Some(W::ErrEUNREACHABLENext)),
    ("E_SWAP_IN_FLIGHT", W::ErrESWAPINFLIGHT, Some(W::ErrESWAPINFLIGHTNext)),
    ("E_SWAP_OVER", W::ErrESWAPOVER, Some(W::ErrESWAPOVERNext)),
    ("E_SWAP_UNREAD", W::ErrESWAPUNREAD, Some(W::ErrESWAPUNREADNext)),
    ("E_SWAP_NO_POOL", W::ErrESWAPNOPOOL, Some(W::ErrESWAPNOPOOLNext)),
    ("E_TX_NOT_YET", W::ErrETXNOTYET, Some(W::ErrETXNOTYETNext)),
    ("E_R1_DOSSIER", W::ErrER1DOSSIER, Some(W::ErrER1DOSSIERNext)),
    ("E_R1_FORM", W::ErrER1FORM, Some(W::ErrER1FORMNext)),
    ("E_P6_NOTHING", W::ErrEP6NOTHING, Some(W::ErrEP6NOTHINGNext)),
    ("E_DISPUTE_WINDOW", W::ErrEDISPUTEWINDOW, Some(W::ErrEDISPUTEWINDOWNext)),
    ("E_P6_NOT_OPEN", W::ErrEP6NOTOPEN, Some(W::ErrEP6NOTOPENNext)),
    ("E_P6_NO_PACK", W::ErrEP6NOPACK, Some(W::ErrEP6NOPACKNext)),
    ("E_P6_OPENED", W::ErrEP6OPENED, Some(W::ErrEP6OPENEDNext)),
    ("E_P6_READONLY", W::ErrEP6READONLY, Some(W::ErrEP6READONLYNext)),
    ("E_P6_SETTLE_EXPIRED", W::ErrEP6SETTLEEXPIRED, Some(W::ErrEP6SETTLEEXPIREDNext)),
    ("E_P6_SETTLE_FORM", W::ErrEP6SETTLEFORM, Some(W::ErrEP6SETTLEFORMNext)),
    ("E_P6_SETTLE_GATE", W::ErrEP6SETTLEGATE, Some(W::ErrEP6SETTLEGATENext)),
    ("E_P6_SHORT", W::ErrEP6SHORT, Some(W::ErrEP6SHORTNext)),
    ("E_CANDS_NO_REGISTRY", W::ErrECANDSNOREGISTRY, Some(W::ErrECANDSNOREGISTRYNext)),
    ("E_CANDS_UNREACHABLE", W::ErrECANDSUNREACHABLE, Some(W::ErrECANDSUNREACHABLENext)),
    ("E_CANDS_NO_DOCUMENT", W::ErrECANDSNODOCUMENT, NONE),
    ("E_CANDS_UNVERIFIED", W::ErrECANDSUNVERIFIED, NONE),
    ("E_CANDS_RETIRED", W::ErrECANDSRETIRED, NONE),
    ("E_CANDS_SUCCEEDED", W::ErrECANDSSUCCEEDED, Some(W::ErrECANDSSUCCEEDEDNext)),
    ("E_COMPLAINT_NO_GUILD", W::ErrECOMPLAINTNOGUILD, Some(W::ErrECOMPLAINTNOGUILDNext)),
    ("E_COMPLAINT_SIGNER", W::ErrECOMPLAINTSIGNER, Some(W::ErrECOMPLAINTSIGNERNext)),
    ("E_COMPLAINT_FORM", W::ErrECOMPLAINTFORM, Some(W::ErrECOMPLAINTFORMNext)),
    ("E_OPEN_OPENED", W::ErrEOPENOPENED, Some(W::ErrEOPENOPENEDNext)),
    ("E_P6_DEPOSIT_SHORT", W::ErrEP6DEPOSITSHORT, Some(W::ErrEP6DEPOSITSHORTNext)),
    ("E_S7_TRANSCRIPT", W::ErrES7TRANSCRIPT, Some(W::ErrES7TRANSCRIPTNext)),
];

const GATES: [(&str, W); 12] = [
    ("sig", W::ErrGateSig),
    ("caller", W::ErrGateCaller),
    ("bond", W::OrdersWhyUnbound),
    ("funds", W::OrdersStateDepositShort),
    ("allowance", W::OrdersWhyAllowance),
    ("window", W::ErrGateWindow),
    ("price", W::OrdersStatePriceStale),
    ("terms", W::ErrGateTerms),
    ("verifier", W::ErrGateVerifier),
    ("current", W::ErrGateCurrent),
    ("revoked", W::ErrGateRevoked),
    ("stage", W::ErrGateStage),
];

pub fn words(name: &str, gate: &str, l: Lang) -> (String, String) {
    if name.is_empty() || name == "E_A1_PRECHECK" || (name == "E_V_PRECHECK" && !gate.is_empty()) {
        let head = GATES.iter().find(|(g, _)| *g == gate).map_or(W::PlAllHiddenAct, |(_, w)| *w);
        return (say(head, l).into(), String::new());
    }
    let form = |p: &str| name.starts_with(p);
    let (head, next) = SAID.iter().find(|(n, ..)| *n == name).map(|(_, h, n)| (*h, *n)).unwrap_or(match () {
        () if form("E_LISTING") || form("E_TERMS") => (W::ErrFormListing, Some(W::ErrFormListingNext)),
        () if form("E_LINK") => (W::ErrFormLink, Some(W::ErrFormLinkNext)),
        () if form("E_PACK") || form("E_RECEIPT") || form("E_CANON") => (W::PlNotOrderFile, Some(W::ErrFormPackNext)),
        () => (W::FirstFailed, Some(W::FaultNextWorkerPanicked)),
    });
    (say(head, l).into(), next.map(|n| say(n, l)).unwrap_or_default().into())
}

pub fn gate_in(detail: &str) -> (&str, &str) {
    match detail.split_once(':') {
        Some((g, w)) if GATES.iter().any(|(x, _)| *x == g) => (g, w),
        _ => ("", detail),
    }
}

pub fn boxed(name: &str, detail: &str, l: Lang) -> Out {
    let (gate, _) = gate_in(detail);
    let (head, next) = words(name, gate, l);
    obj(vec![("head", text(head)), ("next", text(next)), ("raw", text(if detail.is_empty() { name.to_string() } else { format!("{name}\n{detail}") })), ("rawTitle", text(say(W::U3RawError, l)))])
}
