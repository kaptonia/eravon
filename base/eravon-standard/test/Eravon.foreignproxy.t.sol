// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {EravonBase} from "./EravonBase.sol";
import {Eravon} from "../src/Eravon.sol";

/// Answers `stage()` with whatever it was told.
contract FpStage {
    mapping(address => bytes) internal told;

    function tell(address who, bytes calldata w) external {
        told[who] = w;
    }

    function answer(address who) external view returns (bytes memory) {
        return told[who];
    }
}

contract FpLogic {
    FpStage internal immutable BOOK;

    constructor(FpStage b) {
        BOOK = b;
    }

    fallback() external {
        bytes memory r = BOOK.answer(address(this));
        assembly ("memory-safe") {
            return(add(r, 32), mload(r))
        }
    }
}

/// The verifier's address proof hashes the account's own code behind the standard's initcode prefix, so an EIP-1167
/// proxy of any other logic, sent through the public deployer, proves its address under the salt it answers. The code
/// hash line before it is what tells it from an instance.
contract EravonForeignProxy is EravonBase {
    function test_stage_aForeignProxyThatProvesItsOwnAddressIsNoStage() public {
        setUpBase();
        FpStage b = new FpStage();
        FpLogic evil = new FpLogic(b);
        bytes32 s = keccak256("own salt");
        bytes memory rt = abi.encodePacked(hex"363d3d373d3d3d363d73", address(evil), hex"5af43d82803e903d91602b57fd5bf3");
        address f = deployThrough(s, abi.encodePacked(hex"3d602d80600a3d3981f3", rt));
        assertEq(f, create2Address(s, keccak256(abi.encodePacked(hex"3d602d80600a3d3981f3", f.code))), "it proves its address");
        b.tell(f, abi.encode(SELLER, BUYER, true, uint16(0), address(0x1DD9E), s));
        (address a,,,,, bytes32 s2) = Eravon(f).stage();
        assertEq(a, SELLER);
        assertEq(s2, s);
        (bool ok,,,,,) = verifier.stageOf(f, logic.PROXY_CODEHASH());
        assertFalse(ok, "another logic's proxy is no stage");
        // and through init and cancel
        Q memory q = defaultQuote(address(tok), address(0), true);
        bytes memory quote = encodeQuote(q);
        Eravon.OrderTerms memory t = namedTerms(address(0x1DD9E), keccak256("c"), quote, 100 ether);
        t.prev = f;
        fundDeposit(q, 100 ether);
        Eravon inst = deployProxy(t);
        tok.mint(address(inst), 100 ether);
        (bytes memory sb, bytes memory ss) = (buyerSig(t), sellerSig(t));
        vm.prank(SELLER);
        vm.expectRevert(Eravon.BadPrev.selector);
        inst.init(t, quote, sb, ss, new address[](0), new bytes32[](0));
        b.tell(f, abi.encode(SELLER, BUYER, true, uint16(10000), address(0), s));
        vm.prank(BUYER);
        vm.expectRevert(Eravon.StageHeld.selector);
        inst.cancel(t, "");
    }
}
