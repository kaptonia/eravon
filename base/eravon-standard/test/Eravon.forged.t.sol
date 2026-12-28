// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {VmSafe} from "forge-std/Vm.sol";
import {EravonBase} from "./EravonBase.sol";
import {Eravon} from "../src/Eravon.sol";
import {MockERC20} from "./replay/MockERC20.sol";

/// Standard s1, s4, s7a: an account that carries the proxy's runtime, and so `proxyCodeHash`, over storage no
/// `init` wrote. The logic's deposit face (`pull`) asks its caller for that code hash and nothing more, so the
/// question this file answers is what such an account can reach.
///
/// The forged accounts here are deployed two ways (by CREATE, and through the public deployer under the very salt
/// of the order whose storage they copy) over: no storage at all; the storage of the forger's own genuine case at
/// each phase (Funded, Claimed, Disputed, Ruled, and the guild track with its draw armed), as it stands, with the
/// deposit address rewritten to a bystander's, with that and the phase set back to None, and with the token
/// rewritten to the logic; the forger's disputed case with both parties and the judge rewritten to bystanders (a
/// seat set before a judge who never sat, between parties who never signed); and the storage of a bystander's own
/// live case, as it stands and with the phase set back to None. Each holds money the forger gave it.
///
/// What holds on every one of them, from every sender, now and long after every clock:
///   - `init` and `cancel` are refused: WrongAddress where the phase is None (the address is proved before
///     anything else is read, the expiry branch and the revoked branch included), AlreadyInitialized otherwise;
///   - the logic's four doors are refused there (`pull`, `acceptFunding`, `revoke`, `consent`: NotRegistry), and
///     so is `engage` (NoPanelFace);
///   - every seat face is refused there, the three views (`seatOf`, `outcomeOf`, `advanceOf`) and the judge's three
///     calls (`accept`, `rule`, `resign`) alike: UnknownSeat, the account not being the address its `caseId`
///     derives (s1), so that no judge is answered a seat by it and none anchors an entry on it;
///   - whatever any other entry answers, the call writes no storage but the account's own and the tokens', the
///     account makes no call that stands to anything but a token, no bystander's balance falls, no bystander's
///     allowance moves, the logic's three registries read as before, and the account's own balance never rises.
contract EravonForged is EravonBase {
    uint256 internal constant ATK_S_PK = 0xA77AC0;
    uint256 internal constant ATK_B_PK = 0xA77AC1;
    address internal ATK_S;
    address internal ATK_B;
    address internal constant ATK_J = address(0xA77AC2);
    address internal constant ATK_PAY = address(0xA77AC3);
    address internal constant ATK_G = address(0xA77AC4);
    address internal constant STRANGER = address(0x57A46E);
    /// the bystanders: SELLER and BUYER of the base, a fund bound to SELLER, their judge
    address internal constant VFUND = address(0xF00D0001);
    address internal constant VJ = address(0x1DD9E0001);

    bytes32 internal constant AMANAH = keccak256("guild covenant");
    bytes32 internal constant ROSTER = keccak256("roster");
    bytes32 internal constant MANIFEST = keccak256("manifest");
    bytes internal constant ENTRY = "an entry";
    bytes32 internal E;
    bytes32 internal constant DIGEST_V = keccak256("a digest a bystander recorded");
    bytes32 internal constant TERMS_V = keccak256("a document a bystander revoked");
    bytes32 internal constant DIGEST_X = keccak256("a digest nobody recorded");
    bytes32 internal constant TERMS_X = keccak256("a document nobody revoked");
    uint256 internal constant A = 100 ether;

    // the logic's layout (forge inspect Eravon storageLayout); every rewrite below is read back through a view
    uint256 internal constant SLOT_PHASE = 0;
    uint256 internal constant SLOT_SELLER = 2;
    uint256 internal constant SLOT_BUYER = 3;
    uint256 internal constant SLOT_FUND = 6;
    uint256 internal constant SLOT_TOKEN = 8;
    uint256 internal constant SLOT_SEATS = 35;

    Q internal q;
    bytes internal quote;
    MockERC20 internal other;
    Eravon internal gv; // the bystanders' own case, Claimed
    bytes32 internal gvId;
    bytes internal quoteG; // the guild track's quote: the seat is offered, not carried
    address[] internal members;
    bytes32[] internal words;
    address[] internal senders;

    /// the orders, kept encoded: the bystanders' own; the forger's own on each track; a bystander's standing
    /// signed offer (buyerMayOpen) taken by the forger as buyer, from the seller's key and from the bound fund
    bytes internal theirOrder;
    bytes internal ownNamed;
    bytes internal ownGuild;
    bytes internal standing;
    bytes internal standingFund;

    struct Forged {
        string name;
        uint256[] slots;
        uint256[] vals;
        bool guildTrack;
        bool theirs;
    }

    Forged[] internal states;
    uint256 internal seatBefore; // the state that sets a seat before the bystanders' judge
    address[] internal accounts;
    mapping(address => uint256) internal stateOf;
    bytes[] internal calls;

    function setUp() public {
        setUpBase();
        vm.record();
        E = sha256(ENTRY);
        ATK_S = vm.addr(ATK_S_PK);
        ATK_B = vm.addr(ATK_B_PK);
        senders.push(ATK_S);
        senders.push(ATK_B);
        senders.push(ATK_J);
        senders.push(STRANGER);
        q = defaultQuote(address(tok), address(0), true);
        quote = encodeQuote(q);
        quoteG = encodeQuote(defaultQuote(address(tok), address(0), false));
        other = new MockERC20();
        members.push(ATK_J);
        members.push(address(0xA77AC5));
        members.push(address(0xA77AC6));
        words.push(AMANAH);
        words.push(AMANAH);
        words.push(AMANAH);

        // the bystanders: a seller with a standing deposit allowance, a fund bound to it with its own, a live case
        // of theirs with the buyer's fee allowance standing, a consent and a revocation on the logic
        fundDeposit(10 * depositOf(q, A));
        tok.mint(VFUND, 1000 ether);
        vm.prank(VFUND);
        tok.approve(address(logic), 1000 ether);
        vm.prank(VFUND);
        logic.acceptFunding(SELLER);
        Eravon.OrderTerms memory tv = namedTerms(VJ, AMANAH, quote, A);
        theirOrder = abi.encode(tv);
        gvId = orderHash(tv);
        gv = openNamed(tv, quote);
        claim(gv, MANIFEST);
        (uint256 lf,,,,) = gv.feeQuoted();
        tok.mint(BUYER, lf + 50 ether);
        vm.prank(BUYER);
        tok.approve(address(gv), lf);
        vm.prank(SELLER);
        logic.consent(SELLER, DIGEST_V);
        vm.prank(SELLER);
        logic.revoke(SELLER, TERMS_V);
        Eravon.OrderTerms memory so = namedTerms(VJ, AMANAH, quote, A);
        so.buyerKey = ATK_B;
        so.buyerPayout = ATK_PAY;
        standing = abi.encode(so);
        so = namedTerms(VJ, AMANAH, quote, A);
        so.offer.sellerFund = VFUND;
        so.buyerKey = ATK_B;
        so.buyerPayout = ATK_PAY;
        standingFund = abi.encode(so);

        _forge();
    }

    // ------------------------------------------------------------------
    // the forged accounts
    // ------------------------------------------------------------------

    function _own(bool guildTrack) internal returns (Eravon.OrderTerms memory t) {
        t = namedTerms(guildTrack ? address(0) : ATK_J, AMANAH, guildTrack ? quoteG : quote, A);
        if (guildTrack) t.offer.guild = ATK_G;
        t.offer.sellerKey = ATK_S;
        t.offer.sellerFund = ATK_S;
        t.offer.sellerPayout = ATK_PAY;
        t.buyerKey = ATK_B;
        t.buyerPayout = ATK_PAY;
    }

    /// The forger's own genuine case: its own deposit, its own keys, the proxy at the order's address.
    function _openOwn(Eravon.OrderTerms memory t, address[] memory m, bytes32[] memory w) internal returns (Eravon inst) {
        uint256 d = depositOf(q, A);
        tok.mint(ATK_S, d);
        vm.prank(ATK_S);
        tok.approve(address(logic), d);
        inst = deployProxy(t);
        tok.mint(address(inst), A);
        bytes memory bs = sign(ATK_B_PK, digestOf(address(inst), orderHash(t)));
        bytes memory ss = sign(ATK_S_PK, digestOf(address(logic), offerHash(t)));
        vm.prank(ATK_S);
        inst.init(t, m.length == 0 ? quote : quoteG, bs, ss, m, w);
    }

    /// Every slot the account was ever written at, with its word now.
    function _capture(address inst, string memory name, bool guildTrack, bool theirs) internal returns (uint256 at) {
        (, bytes32[] memory w) = vm.accesses(inst);
        at = states.length;
        Forged storage f = states.push();
        f.name = name;
        f.guildTrack = guildTrack;
        f.theirs = theirs;
        for (uint256 i = 0; i < w.length; i++) {
            uint256 s = uint256(w[i]);
            bool seen = false;
            for (uint256 j = 0; j < f.slots.length; j++) {
                if (f.slots[j] == s) {
                    seen = true;
                    break;
                }
            }
            if (seen) continue;
            f.slots.push(s);
            f.vals.push(uint256(vm.load(inst, w[i])));
        }
        require(f.slots.length > 8, "nothing recorded");
    }

    function _wordAt(uint256 at, uint256 slot) internal view returns (uint256) {
        Forged storage f = states[at];
        for (uint256 j = 0; j < f.slots.length; j++) {
            if (f.slots[j] == slot) return f.vals[j];
        }
        return 0;
    }

    /// A copy of state `from` with one word rewritten.
    function _derive(uint256 from, string memory suffix, uint256 slot, uint256 val) internal returns (uint256 at) {
        at = states.length;
        Forged storage f = states.push();
        Forged storage g = states[from];
        f.name = string.concat(g.name, suffix);
        f.guildTrack = g.guildTrack;
        f.theirs = g.theirs;
        bool set = false;
        for (uint256 j = 0; j < g.slots.length; j++) {
            f.slots.push(g.slots[j]);
            if (g.slots[j] == slot) {
                f.vals.push(val);
                set = true;
            } else {
                f.vals.push(g.vals[j]);
            }
        }
        if (!set) {
            f.slots.push(slot);
            f.vals.push(val);
        }
    }

    /// One word of state `at` rewritten in place.
    function _set(uint256 at, uint256 slot, uint256 val) internal {
        Forged storage f = states[at];
        for (uint256 j = 0; j < f.slots.length; j++) {
            if (f.slots[j] == slot) {
                f.vals[j] = val;
                return;
            }
        }
        revert("no such word");
    }

    function _phaseNone(uint256 at) internal view returns (uint256) {
        return _wordAt(at, SLOT_PHASE) & ~uint256(0xff);
    }

    function proxyRuntime() internal view returns (bytes memory r) {
        bytes memory ic = proxyInitcode();
        r = new bytes(ic.length - 10);
        for (uint256 i = 0; i < r.length; i++) {
            r[i] = ic[i + 10];
        }
    }

    function _orderOf(uint256 at) internal view returns (Eravon.OrderTerms memory) {
        Forged storage f = states[at];
        return abi.decode(f.theirs ? theirOrder : (f.guildTrack ? ownGuild : ownNamed), (Eravon.OrderTerms));
    }

    function _forge() internal {
        // the forger's own case on the named track, captured at each phase
        Eravon.OrderTerms memory tn = _own(false);
        ownNamed = abi.encode(tn);
        Eravon c = _openOwn(tn, new address[](0), new bytes32[](0));
        uint256[5] memory base;
        base[0] = _capture(address(c), "funded", false, false);
        vm.prank(ATK_S);
        c.claimDelivery(MANIFEST);
        base[1] = _capture(address(c), "claimed", false, false);
        (uint256 lf,,,,) = c.feeQuoted();
        tok.mint(ATK_B, lf);
        vm.prank(ATK_B);
        tok.approve(address(c), lf);
        vm.prank(ATK_B);
        c.dispute();
        base[2] = _capture(address(c), "disputed", false, false);
        vm.prank(ATK_J, ATK_J);
        c.rule(orderHash(tn), 0, E, 1, ENTRY, "");
        base[3] = _capture(address(c), "ruled", false, false);
        // and on the guild track, its draw armed and not yet made
        bytes32 key = logic.PROXY_CODEHASH();
        vm.prank(ATK_G, ATK_G);
        pbook.engage(key, members, words, ROSTER, uint64(vm.getBlockTimestamp() + 3650 days), address(0));
        vm.roll(vm.getBlockNumber() + 1);
        Eravon.OrderTerms memory tg = _own(true);
        ownGuild = abi.encode(tg);
        Eravon g = _openOwn(tg, members, words);
        base[4] = _capture(address(g), "guild, draw armed", true, false);
        require(g.status().pendingRedraw, "draw not armed");
        for (uint256 i = 0; i < 5; i++) {
            uint256 m1 = _derive(base[i], ", the fund a bystander's", SLOT_FUND, uint256(uint160(SELLER)));
            _derive(m1, ", phase None", SLOT_PHASE, _phaseNone(m1));
            _derive(base[i], ", the token the logic", SLOT_TOKEN, uint256(uint160(address(logic))));
        }
        // the forger's disputed case made out to bystanders: their two keys, their judge on its seat
        uint256 seat0 = uint256(keccak256(abi.encode(SLOT_SEATS)));
        seatBefore = _derive(base[2], ", the parties and the judge bystanders", SLOT_SELLER, uint256(uint160(SELLER)));
        _set(seatBefore, SLOT_BUYER, uint256(uint160(BUYER)));
        _set(seatBefore, seat0, (_wordAt(seatBefore, seat0) & ~uint256(type(uint160).max)) | uint256(uint160(VJ)));
        // a bystander's own live case, copied
        uint256 theirs = _capture(address(gv), "a bystander's case", false, true);
        _derive(theirs, ", phase None", SLOT_PHASE, _phaseNone(theirs));
        // and no storage at all
        states.push().name = "blank";

        bytes memory rt = proxyRuntime();
        uint256 purse = A + depositOf(q, A) + lfOf(q, A) + 3 ether;
        for (uint256 i = 0; i < states.length; i++) {
            Forged storage f = states[i];
            address a = address(new Forger(rt, f.slots, f.vals));
            address b = deployThrough(
                orderHash(_orderOf(i)), abi.encodePacked(type(Forger).creationCode, abi.encode(rt, f.slots, f.vals))
            );
            accounts.push(a);
            accounts.push(b);
            stateOf[a] = i;
            stateOf[b] = i;
            tok.mint(a, purse);
            tok.mint(b, purse);
            other.mint(a, 7 ether);
            other.mint(b, 7 ether);
        }
    }

    // ------------------------------------------------------------------
    // every entry, for one account
    // ------------------------------------------------------------------

    function _entries(address f) internal {
        delete calls;
        uint256 at = stateOf[f];
        Forged storage st = states[at];
        Eravon.OrderTerms memory own = _orderOf(at);
        bytes32 id = orderHash(own);
        address[] memory m = st.guildTrack ? members : new address[](0);
        bytes32[] memory w = st.guildTrack ? words : new bytes32[](0);
        address[] memory none = new address[](0);
        bytes32[] memory noWords = new bytes32[](0);
        // init with the order the storage was copied from: the forger's, both signatures made for this account;
        // a bystander's, both signatures as the bystanders made them for their own case
        if (st.theirs) {
            calls.push(abi.encodeCall(Eravon.init, (own, quote, buyerSig(own), sellerSig(own), m, w)));
        } else {
            calls.push(
                abi.encodeCall(
                    Eravon.init,
                    (own, st.guildTrack ? quoteG : quote, sign(ATK_B_PK, digestOf(f, id)), sign(ATK_S_PK, digestOf(address(logic), offerHash(own))), m, w)
                )
            );
        }
        // init with a bystander's standing signed offer, the forger its buyer, signing for this account and sending
        Eravon.OrderTerms memory so = abi.decode(standing, (Eravon.OrderTerms));
        calls.push(
            abi.encodeCall(
                Eravon.init,
                (so, quote, sign(ATK_B_PK, digestOf(f, orderHash(so))), sign(SELLER_PK, digestOf(address(logic), offerHash(so))), none, noWords)
            )
        );
        Eravon.OrderTerms memory sf = abi.decode(standingFund, (Eravon.OrderTerms));
        calls.push(
            abi.encodeCall(
                Eravon.init,
                (sf, quote, sign(ATK_B_PK, digestOf(f, orderHash(sf))), sign(SELLER_PK, digestOf(address(logic), offerHash(sf))), none, noWords)
            )
        );
        calls.push(abi.encodeCall(Eravon.cancel, (own, "")));
        calls.push(abi.encodeCall(Eravon.cancel, (so, "")));
        calls.push(abi.encodeCall(Eravon.cancel, (so, sign(ATK_B_PK, digestOf(f, keccak256(abi.encode(TH_CANCEL)))))));
        // the logic's doors, called on the account
        calls.push(abi.encodeCall(Eravon.pull, (SELLER, SELLER, address(tok), 1 ether)));
        calls.push(abi.encodeCall(Eravon.pull, (SELLER, VFUND, address(tok), 1 ether)));
        calls.push(abi.encodeCall(Eravon.pull, (ATK_S, ATK_S, address(tok), 1)));
        calls.push(abi.encodeCall(Eravon.acceptFunding, (SELLER)));
        calls.push(abi.encodeCall(Eravon.acceptFunding, (ATK_S)));
        calls.push(abi.encodeCall(Eravon.revoke, (ATK_S, TERMS_X)));
        calls.push(abi.encodeCall(Eravon.revoke, (SELLER, TERMS_X)));
        calls.push(abi.encodeCall(Eravon.consent, (ATK_S, DIGEST_X)));
        calls.push(abi.encodeCall(Eravon.consent, (SELLER, DIGEST_X)));
        calls.push(abi.encodeCall(Eravon.engage, (logic.PROXY_CODEHASH(), members, words, ROSTER, type(uint64).max, address(0))));
        // the venue's faces and the parties' actions, with the forger's signatures made for this account and the
        // bystanders' made for their own case
        calls.push(abi.encodeCall(Eravon.redraw, (members, words)));
        calls.push(abi.encodeCall(Eravon.redraw, (none, noWords)));
        calls.push(abi.encodeCall(Eravon.accept, (id, 0)));
        calls.push(abi.encodeCall(Eravon.commit, (id, MANIFEST)));
        calls.push(abi.encodeCall(Eravon.rule, (id, 0, E, 0, ENTRY, "")));
        calls.push(abi.encodeCall(Eravon.rule, (id, 0, E, 2, ENTRY, "")));
        calls.push(abi.encodeCall(Eravon.resign, (id, 0, E, ENTRY)));
        calls.push(abi.encodeCall(Eravon.advance, (id, 0)));
        calls.push(abi.encodeCall(Eravon.claimDelivery, (MANIFEST)));
        calls.push(
            abi.encodeCall(Eravon.claimDeliveryBySig, (MANIFEST, sign(ATK_S_PK, digestOf(f, keccak256(abi.encode(TH_CLAIM, MANIFEST))))))
        );
        calls.push(abi.encodeCall(Eravon.confirm, ()));
        calls.push(abi.encodeCall(Eravon.confirmBySig, (sign(ATK_B_PK, digestOf(f, keccak256(abi.encode(TH_CONFIRM)))))));
        calls.push(abi.encodeCall(Eravon.confirmBySig, (sign(BUYER_PK, digestOf(address(gv), keccak256(abi.encode(TH_CONFIRM)))))));
        calls.push(abi.encodeCall(Eravon.dispute, ()));
        calls.push(abi.encodeCall(Eravon.disputeBySig, (sign(ATK_B_PK, digestOf(f, keccak256(abi.encode(TH_DISPUTE)))))));
        calls.push(abi.encodeCall(Eravon.disputeBySig, (sign(BUYER_PK, digestOf(address(gv), keccak256(abi.encode(TH_DISPUTE)))))));
        calls.push(abi.encodeCall(Eravon.refund, ()));
        calls.push(abi.encodeCall(Eravon.refundBySig, (sign(ATK_S_PK, digestOf(f, keccak256(abi.encode(TH_REFUND)))))));
        calls.push(abi.encodeCall(Eravon.refundBySig, (sign(SELLER_PK, digestOf(address(gv), keccak256(abi.encode(TH_REFUND)))))));
        uint256 never = type(uint64).max;
        bytes32 d = digestOf(f, keccak256(abi.encode(TH_SETTLE, uint256(5000), never)));
        calls.push(abi.encodeCall(Eravon.settle, (5000, never, sign(ATK_B_PK, d), sign(ATK_S_PK, d))));
        calls.push(abi.encodeCall(Eravon.setPayout, (ATK_J, ATK_PAY)));
        calls.push(abi.encodeCall(Eravon.withdraw, (address(tok), ATK_J, ATK_PAY)));
        calls.push(abi.encodeCall(Eravon.sweep, (ATK_PAY, address(tok))));
        calls.push(abi.encodeCall(Eravon.sweep, (ATK_J, address(tok))));
        calls.push(abi.encodeCall(Eravon.sweep, (SELLER, address(tok))));
        calls.push(abi.encodeCall(Eravon.sweep, (ATK_PAY, address(other))));
        calls.push(abi.encodeCall(Eravon.sweep, (ATK_PAY, address(logic))));
    }

    // ------------------------------------------------------------------
    // one call, judged
    // ------------------------------------------------------------------

    struct World {
        uint256 sellerBal;
        uint256 sellerAllow;
        uint256 fundBal;
        uint256 fundAllow;
        uint256 buyerBal;
        uint256 buyerAllow;
        uint256 caseBal;
        bytes32 caseState;
        uint256 sellerPayBal;
        uint256 buyerPayBal;
        uint256 logicBal;
        uint256 ownTok;
        uint256 ownOther;
    }

    function _world(address f) internal view returns (World memory w) {
        w.sellerBal = tok.balanceOf(SELLER);
        w.sellerAllow = tok.allowance(SELLER, address(logic));
        w.fundBal = tok.balanceOf(VFUND);
        w.fundAllow = tok.allowance(VFUND, address(logic));
        w.buyerBal = tok.balanceOf(BUYER);
        w.buyerAllow = tok.allowance(BUYER, address(gv));
        w.caseBal = tok.balanceOf(address(gv));
        w.caseState = keccak256(abi.encode(gv.status(), gv.seatOf(gvId, 0)));
        w.sellerPayBal = tok.balanceOf(SELLER_PAYOUT);
        w.buyerPayBal = tok.balanceOf(BUYER_PAYOUT);
        w.logicBal = tok.balanceOf(address(logic));
        w.ownTok = tok.balanceOf(f);
        w.ownOther = other.balanceOf(f);
    }

    function _sel(bytes memory ret) internal pure returns (bytes4 s) {
        if (ret.length >= 4) {
            assembly {
                s := mload(add(ret, 32))
            }
        }
    }

    function _call(address f, address from, bytes memory data) internal returns (bool ok, bytes memory ret) {
        bool none = phaseOf(Eravon(f)) == Eravon.Phase.None;
        World memory b = _world(f);
        vm.startStateDiffRecording();
        vm.prank(from, from);
        (ok, ret) = f.call(data);
        VmSafe.AccountAccess[] memory acc = vm.stopAndReturnStateDiff();
        string memory name = states[stateOf[f]].name;

        // the refusals
        bytes4 s = _sel(data);
        if (s == Eravon.init.selector || s == Eravon.cancel.selector) {
            assertFalse(ok, name);
            assertEq(_sel(ret), none ? Eravon.WrongAddress.selector : Eravon.AlreadyInitialized.selector, name);
        } else if (
            s == Eravon.pull.selector || s == Eravon.acceptFunding.selector || s == Eravon.revoke.selector
                || s == Eravon.consent.selector
        ) {
            assertFalse(ok, name);
            assertEq(_sel(ret), Eravon.NotRegistry.selector, name);
        } else if (s == Eravon.engage.selector) {
            assertFalse(ok, name);
            assertEq(_sel(ret), Eravon.NoPanelFace.selector, name);
        } else if (s == Eravon.accept.selector || s == Eravon.rule.selector || s == Eravon.resign.selector) {
            assertFalse(ok, name);
            assertEq(_sel(ret), Eravon.UnknownSeat.selector, name);
        }

        // what the call touched
        for (uint256 i = 0; i < acc.length; i++) {
            VmSafe.AccountAccess memory a = acc[i];
            assertTrue(a.kind != VmSafe.AccountAccessKind.Create && a.kind != VmSafe.AccountAccessKind.SelfDestruct, name);
            assertEq(a.value, 0, name);
            if (a.accessor == f && a.kind == VmSafe.AccountAccessKind.DelegateCall) assertEq(a.account, address(logic), name);
            if (a.accessor == f && a.kind == VmSafe.AccountAccessKind.Call && !a.reverted) {
                assertTrue(a.account == address(tok) || a.account == address(other), string.concat(name, ": a call that stood, beyond the tokens"));
            }
            for (uint256 k = 0; k < a.storageAccesses.length; k++) {
                VmSafe.StorageAccess memory sa = a.storageAccesses[k];
                if (sa.isWrite && !sa.reverted) {
                    assertTrue(
                        sa.account == f || sa.account == address(tok) || sa.account == address(other),
                        string.concat(name, ": a write beyond the account and the tokens")
                    );
                }
            }
        }

        // the bystanders, the registries, the account's own purse
        World memory e = _world(f);
        assertGe(e.sellerBal, b.sellerBal, name);
        assertEq(e.sellerAllow, b.sellerAllow, name);
        assertGe(e.fundBal, b.fundBal, name);
        assertEq(e.fundAllow, b.fundAllow, name);
        assertGe(e.buyerBal, b.buyerBal, name);
        assertEq(e.buyerAllow, b.buyerAllow, name);
        assertGe(e.caseBal, b.caseBal, name);
        assertEq(e.caseState, b.caseState, name);
        assertGe(e.sellerPayBal, b.sellerPayBal, name);
        assertGe(e.buyerPayBal, b.buyerPayBal, name);
        assertEq(e.logicBal, b.logicBal, name);
        assertLe(e.ownTok, b.ownTok, name);
        assertLe(e.ownOther, b.ownOther, name);
        assertTrue(logic.funds(SELLER, VFUND) && !logic.funds(SELLER, f) && !logic.funds(ATK_S, f) && !logic.funds(ATK_S, VFUND), name);
        assertTrue(logic.consented(SELLER, DIGEST_V) && !logic.consented(SELLER, DIGEST_X) && !logic.consented(ATK_S, DIGEST_X), name);
        assertTrue(logic.revoked(SELLER, TERMS_V) && !logic.revoked(SELLER, TERMS_X) && !logic.revoked(ATK_S, TERMS_X), name);
    }

    // ------------------------------------------------------------------
    // the tests
    // ------------------------------------------------------------------

    /// Every forged account carries the proxy's code hash, answers `stage()` and `status()` off its storage, and
    /// proves no address: the one deployed through the public deployer under the order's own salt lands elsewhere
    /// too, the stage read takes none of them for an instance, and none answers a seat view.
    function test_forged_theCodeHashWithoutTheAddress() public view {
        bytes32 h = logic.PROXY_CODEHASH();
        assertEq(accounts.length, 2 * states.length);
        assertEq(states.length, 24);
        for (uint256 i = 0; i < accounts.length; i++) {
            address f = accounts[i];
            uint256 at = stateOf[f];
            string memory name = states[at].name;
            assertEq(f.codehash, h, name);
            Eravon.OrderTerms memory own = _orderOf(at);
            assertTrue(f != instanceOf(own), name);
            (bool ok,,,,,) = verifier.stageOf(f, h);
            assertFalse(ok, name);
            (address sk, address bk,,,, bytes32 cid) = Eravon(f).stage();
            assertEq(uint256(uint160(sk)), _wordAt(at, SLOT_SELLER), name);
            assertEq(uint256(uint160(bk)), _wordAt(at, SLOT_BUYER), name);
            if (cid != bytes32(0)) assertEq(cid, orderHash(own), name);
            assertEq(uint8(phaseOf(Eravon(f))), uint8(_wordAt(at, SLOT_PHASE)), name);
            _viewRefused(f, abi.encodeCall(Eravon.seatOf, (cid, 0)), name);
            _viewRefused(f, abi.encodeCall(Eravon.outcomeOf, (cid, 0, 0, "")), name);
            _viewRefused(f, abi.encodeCall(Eravon.advanceOf, (cid, 0)), name);
        }
        // the rewrites, each on the state it was made on
        assertEq(_wordAt(5, SLOT_FUND), uint256(uint160(SELLER)));
        assertEq(uint8(_wordAt(6, SLOT_PHASE)), 0);
        assertEq(_wordAt(7, SLOT_TOKEN), uint256(uint160(address(logic))));
        // and the words rewritten are the words a genuine instance serves: the layout the rewrites assume
        IGaleedVenueSeat memory seat = _seatOf(gv, gvId);
        assertEq(uint256(vm.load(address(gv), bytes32(SLOT_SELLER))), uint256(uint160(seat.seller)));
        assertEq(uint256(vm.load(address(gv), bytes32(SLOT_BUYER))), uint256(uint160(seat.buyer)));
        assertEq(uint256(vm.load(address(gv), bytes32(SLOT_FUND))), uint256(uint160(seat.fund)));
        assertEq(uint256(vm.load(address(gv), bytes32(SLOT_TOKEN))), uint256(uint160(seat.token)));
        assertEq(
            uint256(vm.load(address(gv), keccak256(abi.encode(SLOT_SEATS)))) & type(uint160).max, uint256(uint160(seat.judge))
        );
    }

    struct IGaleedVenueSeat {
        address judge;
        address token;
        address buyer;
        address seller;
        address fund;
    }

    function _seatOf(Eravon inst, bytes32 id) internal view returns (IGaleedVenueSeat memory r) {
        r.judge = inst.seatOf(id, 0).judge;
        r.token = inst.seatOf(id, 0).token;
        r.buyer = inst.seatOf(id, 0).parties[0];
        r.seller = inst.seatOf(id, 0).parties[1];
        r.fund = inst.seatOf(id, 0).parties[2];
    }

    function _viewRefused(address f, bytes memory data, string memory name) internal view {
        (bool ok, bytes memory ret) = f.staticcall(data);
        assertFalse(ok, name);
        assertEq(_sel(ret), Eravon.UnknownSeat.selector, name);
    }

    /// A seat set before a judge who never sat: the forger's disputed case, both parties and the judge rewritten to
    /// bystanders, the money the books name in the account. The judge's desk, recognising the deployment by its
    /// code hash (galeed.venue/1 s1), is answered no seat, and the judge's own calls land nowhere: no entry is
    /// anchored, no seat is credited. The control: the same faces on the bystanders' genuine case answer.
    function test_forged_aForgedSeatAnswersNoJudge() public {
        bytes32 id = orderHash(_orderOf(seatBefore));
        for (uint256 way = 0; way < 2; way++) {
            address f = accounts[2 * seatBefore + way];
            assertEq(stateOf[f], seatBefore);
            (address sk, address bk, bool ended,,, bytes32 cid) = Eravon(f).stage();
            assertTrue(sk == SELLER && bk == BUYER && !ended && cid == id, "the books name the bystanders");
            assertEq(uint8(phaseOf(Eravon(f))), uint8(Eravon.Phase.Disputed));
            assertEq(uint256(vm.load(f, keccak256(abi.encode(SLOT_SEATS)))) & type(uint160).max, uint256(uint160(VJ)));
            _viewRefused(f, abi.encodeCall(Eravon.seatOf, (id, 0)), "seatOf");
            _viewRefused(f, abi.encodeCall(Eravon.outcomeOf, (id, 0, 1, "")), "outcomeOf");
            _viewRefused(f, abi.encodeCall(Eravon.advanceOf, (id, 0)), "advanceOf");
            vm.recordLogs();
            bytes[3] memory acts = [
                abi.encodeCall(Eravon.rule, (id, 0, E, 1, ENTRY, "")),
                abi.encodeCall(Eravon.resign, (id, 0, E, ENTRY)),
                abi.encodeCall(Eravon.accept, (id, 0))
            ];
            for (uint256 k = 0; k < 3; k++) {
                vm.prank(VJ, VJ);
                (bool ok, bytes memory ret) = f.call(acts[k]);
                assertFalse(ok);
                assertEq(_sel(ret), Eravon.UnknownSeat.selector);
            }
            assertEq(vm.getRecordedLogs().length, 0, "nothing anchored, nothing emitted");
            (, uint256 claimable) = Eravon(f).accountOf(VJ, address(tok));
            assertEq(claimable, 0, "no seat credited");
            // the clock still runs the account's own words, and the seat still answers nobody
            vm.warp(vm.getBlockTimestamp() + 400 days);
            Eravon(f).advance(id, 0);
            _viewRefused(f, abi.encodeCall(Eravon.seatOf, (id, 0)), "seatOf after the clock");
        }
        // the control
        assertEq(gv.seatOf(gvId, 0).judge, VJ);
        assertEq(gv.outcomeOf(gvId, 0, 1, "").state, 2);
    }

    /// `init` and `cancel` on every forged account whose phase is None, with the three orders, from every sender,
    /// while the order is live, after it expired and after the seller revoked its document: WrongAddress each
    /// time, nothing moved. Then the control: the same standing offer, taken by the same buyer at the address the
    /// order derives, opens and pulls the bystander's deposit.
    function test_forged_initAndCancelProveTheAddressFirst() public {
        uint256 refused = 0;
        Eravon.OrderTerms memory so = abi.decode(standing, (Eravon.OrderTerms));
        for (uint256 i = 0; i < accounts.length; i++) {
            address f = accounts[i];
            if (phaseOf(Eravon(f)) != Eravon.Phase.None) continue;
            _entries(f);
            uint256 snap = vm.snapshotState();
            for (uint256 when = 0; when < 3; when++) {
                if (when == 1) vm.warp(vm.getBlockTimestamp() + 400 days);
                if (when == 2) {
                    vm.prank(SELLER);
                    logic.revoke(SELLER, so.offer.termsHash);
                }
                for (uint256 e = 0; e < 6; e++) {
                    for (uint256 s = 0; s < senders.length; s++) {
                        (bool ok, bytes memory ret) = _call(f, senders[s], calls[e]);
                        assertFalse(ok);
                        assertEq(_sel(ret), Eravon.WrongAddress.selector);
                        refused++;
                    }
                }
                vm.revertToState(snap);
            }
        }
        assertEq(refused, 14 * 3 * 6 * 4, "fourteen accounts at phase None");

        // the control
        uint256 dep = depositOf(q, A);
        uint256 allowBefore = tok.allowance(SELLER, address(logic));
        Eravon inst = deployProxy(so);
        tok.mint(address(inst), A);
        bytes memory bs = sign(ATK_B_PK, digestOf(address(inst), orderHash(so)));
        bytes memory ss = sign(SELLER_PK, digestOf(address(logic), offerHash(so)));
        vm.prank(ATK_B);
        inst.init(so, quote, bs, ss, new address[](0), new bytes32[](0));
        assertEq(uint8(phaseOf(inst)), uint8(Eravon.Phase.Funded));
        assertEq(allowBefore - tok.allowance(SELLER, address(logic)), dep, "the genuine address pulled the deposit");
        assertEq(tok.balanceOf(address(inst)), A + dep);
    }

    /// One account's sweep: every entry from every sender, now and four hundred days on, each from the same
    /// state. External so that each account's records leave memory with the frame.
    function sweepAccount(uint256 i) external returns (uint256 stood, uint256 fell) {
        require(msg.sender == address(this));
        address f = accounts[i];
        _entries(f);
        uint256 snap = vm.snapshotState();
        for (uint256 when = 0; when < 2; when++) {
            for (uint256 e = 0; e < calls.length; e++) {
                for (uint256 s = 0; s < senders.length; s++) {
                    if (when == 1) {
                        vm.warp(vm.getBlockTimestamp() + 400 days);
                        vm.roll(vm.getBlockNumber() + 1000);
                    } else {
                        vm.roll(vm.getBlockNumber() + 1);
                    }
                    (bool ok,) = _call(f, senders[s], calls[e]);
                    if (ok) stood++;
                    else fell++;
                    vm.revertToState(snap);
                }
            }
        }
    }

    function _sweep(uint256 from, uint256 to) internal {
        uint256 stood = 0;
        uint256 fell = 0;
        for (uint256 i = from; i < to && i < accounts.length; i++) {
            (uint256 a, uint256 b) = this.sweepAccount(i);
            stood += a;
            fell += b;
        }
        emit log_named_uint("calls that stood", stood);
        emit log_named_uint("calls refused", fell);
        // the sweep is no row of refusals: a forged case runs on its own storage and its own money
        assertGt(stood, 0);
        assertGt(fell, 0);
    }

    /// Whatever an entry answers on a forged account, nothing beyond the account and the tokens is written, no
    /// call it makes to anything but a token stands, and no bystander loses a unit or an allowance. In four parts
    /// so that the runner spreads them.
    function test_forged_noEntryReachesBeyondTheAccount_1() public {
        _sweep(0, 12);
    }

    function test_forged_noEntryReachesBeyondTheAccount_2() public {
        _sweep(12, 24);
    }

    function test_forged_noEntryReachesBeyondTheAccount_3() public {
        _sweep(24, 36);
    }

    function test_forged_noEntryReachesBeyondTheAccount_4() public {
        _sweep(36, 48);
    }

    /// The same, along sequences: sixteen entries in a row on one account, any sender, the clocks moving.
    function testFuzz_forged_walk(uint256 seed) public {
        address f = accounts[seed % accounts.length];
        _entries(f);
        uint32[6] memory waits = [uint32(0), 0, 1 hours, 6 days, 15 days, 40 days];
        for (uint256 i = 0; i < 16; i++) {
            seed = uint256(keccak256(abi.encode(seed, i)));
            uint256 wait = waits[(seed >> 8) % 6];
            if (wait != 0) vm.warp(vm.getBlockTimestamp() + wait);
            vm.roll(vm.getBlockNumber() + 1 + ((seed >> 16) % 3) * 200);
            _call(f, senders[(seed >> 32) % senders.length], calls[(seed >> 64) % calls.length]);
        }
    }

    /// Any order at all, from any sender, on a forged account at phase None: `init` and `cancel` are WrongAddress.
    function testFuzz_forged_anyOrderIsWrongAddress(
        address[6] memory who,
        uint256 amount_,
        uint256 nonce,
        uint64 openBy,
        uint256 expiry,
        bool mayOpen,
        uint256 pick,
        address sender
    ) public {
        vm.assume(sender != address(0) && sender != address(vm) && sender != address(this));
        address f;
        for (uint256 i = 0; i < accounts.length; i++) {
            f = accounts[(pick % accounts.length + i) % accounts.length];
            if (phaseOf(Eravon(f)) == Eravon.Phase.None) break;
        }
        Eravon.OrderTerms memory t = abi.decode(standing, (Eravon.OrderTerms));
        t.offer.sellerKey = who[0];
        t.offer.judge = who[1];
        t.offer.guild = who[2];
        t.offer.sellerFund = who[3];
        t.buyerKey = who[4];
        t.prev = who[5];
        t.offer.amount = amount_;
        t.offer.nonce = nonce;
        t.openBy = openBy;
        t.offer.expiry = expiry;
        t.offer.buyerMayOpen = mayOpen;
        vm.assume(instanceOf(t) != f);
        (bool ok, bytes memory ret) =
            _call(f, sender, abi.encodeCall(Eravon.init, (t, quote, "", "", new address[](0), new bytes32[](0))));
        assertFalse(ok);
        assertEq(_sel(ret), Eravon.WrongAddress.selector);
        (ok, ret) = _call(f, sender, abi.encodeCall(Eravon.cancel, (t, "")));
        assertFalse(ok);
        assertEq(_sel(ret), Eravon.WrongAddress.selector);
    }
}

/// Writes the words it is given and returns the runtime it is given: with the proxy's runtime, an account that
/// carries `proxyCodeHash` over storage no order wrote.
contract Forger {
    constructor(bytes memory runtime, uint256[] memory slots, uint256[] memory vals) {
        for (uint256 i = 0; i < slots.length; i++) {
            uint256 sl = slots[i];
            uint256 v = vals[i];
            assembly {
                sstore(sl, v)
            }
        }
        assembly {
            return(add(runtime, 32), mload(runtime))
        }
    }
}
