use crate::say::Lang;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Own {
    AfterAskBack,
    AfterDoneCancel,
    AfterDoneCancelSub,
    AfterDoneConfirm,
    AfterDoneConfirmSub,
    AfterDoneDispute,
    AfterDoneDisputeSub,
    AfterIntoCase,
    AfterLeftOver,
    AfterMayTake,
    AfterReturned,
    AfterSealed,
    AfterSellerKeeps,
    AfterSettleHandHow,
    AfterSign,
    AfterToYou,
    AfterTook,
    AfterYouGet,
    MoveHanded,
    SetAheadLater,
    SetAgent,
    SetFeeRetryOrWallet,
    SetFeeUseWallet,
    SetGlCheck,
}

const SAID: [[&str; 6]; 24] = [
    ["申请退回", "Refund requested", "Reembolso pedido", "المبلغ المطلوب استرداده", "Remboursement demandé", "Dana yang diminta kembali"],
    ["已撤单", "Order cancelled", "Pedido cancelado", "أ\u{64f}لغي الطلب", "Commande annulée", "Pesanan dibatalkan"],
    ["款项将原额退回", "The payment will be returned in full", "Se devolverá todo el pago", "سي\u{64f}عاد المبلغ كامل\u{64b}ا", "Le paiement sera intégralement rendu", "Pembayaran dikembalikan penuh"],
    ["已确认收货", "Receipt confirmed", "Recepción confirmada", "تم تأكيد الاستلام", "Réception confirmée", "Penerimaan dikonfirmasi"],
    ["货款将发放给卖家", "The payment will be released to the seller", "El dinero se pagará al vendedor", "سي\u{64f}دفع المبلغ للبائع", "L'argent sera versé au vendeur", "Dana akan dibayarkan ke penjual"],
    ["退款申请已提交", "Refund request submitted", "Solicitud de reembolso enviada", "ق\u{64f}د\u{651}م طلب استرداد المال", "Demande de remboursement envoyée", "Permintaan dana kembali terkirim"],
    ["等待判官裁决", "Waiting for the judge's ruling", "Falta la decisión del juez", "بانتظار حكم القاضي", "En attente de la décision du juge", "Menunggu putusan hakim"],
    ["放进订单合约", "Into the order contract", "Al contrato del pedido", "إلى عقد الطلب", "Vers le contrat de la commande", "Ke kontrak pesanan"],
    ["这笔款项留在订单合约里", "Still held in the order contract", "Sigue en el contrato del pedido", "ما زال في عقد الطلب", "Reste dans le contrat de la commande", "Masih di kontrak pesanan"],
    ["可取回", "Available to withdraw", "Se puede retirar", "يمكن سحبه", "Retirable", "Bisa ditarik"],
    ["已退回 {0}", "Returned {0}", "{0} devueltos", "أ\u{64f}عيد {0}", "{0} rendus", "{0} dikembalikan"],
    ["已为判官加密 {0} 个文件,已下载", "Encrypted {0} files for the judge and downloaded them", "{0} archivos cifrados para el juez y descargados", "ش\u{64f}ف\u{651}رت {0} ملفات للقاضي ون\u{64f}ز\u{651}لت", "{0} fichiers chiffrés pour le juge et téléchargés", "{0} berkas dienkripsi untuk hakim dan diunduh"],
    ["卖家留下 {0}", "The seller keeps {0}", "El vendedor se queda con {0}", "يحتفظ البائع بـ {0}", "Le vendeur garde {0}", "Penjual menerima {0}"],
    ["把签名发给卖家,卖家提交后和解生效", "Send the signature to the seller; it takes effect once the seller submits it", "Envíe la firma al vendedor; el acuerdo vale cuando la presenta", "أرسل التوقيع إلى البائع؛ تسري التسوية عندما يقد\u{651}مه", "Envoyez la signature au vendeur\u{a0}; l'accord prend effet dès qu'il la soumet", "Kirim tanda tangan ke penjual; kesepakatan berlaku setelah penjual mengajukannya"],
    ["确认签名", "Sign", "Firmar", "التوقيع", "Signer", "Tanda tangani"],
    ["退给你", "Returned to you", "Para usted", "يعود إليك", "Pour vous", "Kembali ke Anda"],
    ["已取回 {0}", "Withdrew {0}", "{0} retirados", "س\u{64f}حب {0}", "{0} retirés", "{0} ditarik"],
    ["你将收到", "You will receive", "Usted recibe", "ستستلم", "Vous recevez", "Anda menerima"],
    ["这几单已交出确认,请勿在应用里申请退款", "You have already handed over the confirmation for these orders; do not ask for a refund on them in the app", "Ya entregó la confirmación de estos pedidos; no pida su reembolso en la aplicación", "سبق أن سل\u{651}مت تأكيد هذه الطلبات؛ لا تطلب استرداد أموالها في التطبيق", "Vous avez déjà remis la confirmation de ces commandes\u{a0}; ne demandez pas leur remboursement dans l'application", "Konfirmasi pesanan ini sudah Anda serahkan; jangan minta dana kembali untuknya di aplikasi"],
    ["余下的 ETH 留在 Eravon 网页钱包,之后要手续费的步骤还能用", "The ETH left over stays in the Eravon web wallet for later steps that need a fee", "El ETH sobrante queda en la billetera web de Eravon para los pasos que lleven comisión", "يبقى ما يزيد من ETH في محفظة Eravon على الويب للخطوات اللاحقة التي تحتاج رسوم\u{64b}ا", "L'ETH restant reste dans le portefeuille web Eravon pour les prochaines étapes payantes", "Sisa ETH tetap di dompet web Eravon untuk langkah berikutnya yang butuh biaya"],
    ["Grok Bot 专用钥匙", "Grok Bot keys", "Claves de Grok Bot", "مفاتيح Grok Bot", "Clés Grok Bot", "Kunci Grok Bot"],
    ["可重试,或改用外部钱包补手续费", "Retry, or top up the fee from another wallet instead", "Reintente o añada la comisión desde otra cartera", "حاول مرة أخرى أو غط\u{650}\u{651} الرسوم من محفظة أخرى", "Réessayez, ou payez les frais depuis un autre portefeuille", "Coba lagi, atau tambah biaya dari dompet lain"],
    ["可改用外部钱包补手续费", "You can top up the fee from another wallet instead", "Puede añadir la comisión desde otra cartera", "يمكنك تغطية الرسوم من محفظة أخرى", "Vous pouvez payer les frais depuis un autre portefeuille", "Anda bisa menambah biaya dari dompet lain"],
    ["结算合约与此浏览器里的记录不一致,未签名", "The settlement contract does not match the record in this browser; nothing was signed", "El contrato de liquidación no coincide con el registro de este navegador; no se firmó nada", "عقد التسوية لا يطابق السجل في هذا المتصفح؛ لم ي\u{64f}وق\u{64e}\u{651}ع شيء", "Le contrat de règlement ne correspond pas au registre de ce navigateur\u{a0}; rien n'a été signé", "Kontrak penyelesaian tidak cocok dengan catatan di browser ini; tidak ada yang ditandatangani"],
];

pub fn own(w: Own, l: Lang) -> &'static str {
    SAID[w as usize][l as usize]
}

pub fn owned(w: Own, l: Lang, args: &[&str]) -> String {
    args.iter().enumerate().fold(own(w, l).to_string(), |s, (i, a)| s.replace(&format!("{{{i}}}"), a))
}
