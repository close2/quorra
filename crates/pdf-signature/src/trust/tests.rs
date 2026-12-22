//! RFC 5280 section 6.1 exercised over a hierarchy this project issued.
//!
//! **Why a hierarchy of our own and not the corpus's.** Every certificate in the corpus's ten
//! signature values is a real one issued by a real authority, and this project holds none of
//! those authorities' private keys — so no corpus document can furnish a path whose *positive*
//! outcome is known in advance, and none can furnish the negatives below at all: a certificate
//! that is not a CA signing another, a `keyUsage` that forbids it, a path one certificate longer
//! than a `pathLenConstraint` permits. Each of those has to be *issued* to exist. `openssl` issued
//! them once and the DER is pasted in, the way `crate::x509_fixtures` already does.
//!
//! **Every negative here is calibrated against the positive beside it** (trap 13): the first test
//! validates the whole chain, and each test after it changes exactly one thing — one bit of a
//! signature, one instant, one extension, one certificate in the middle — and names the refusal
//! that change must produce. A sweep that only ever saw green would be a sentence about the test
//! rather than about the algorithm.

use super::{
    CertifiedKey, MAX_CANDIDATES, Material, PathRefusal, Purpose, Revocation, SearchBound, Trust,
    TrustAnchor, TrustAnchors, validate, validate_for,
};
use crate::x509::{Certificate, Instant, parse};

/// 2026-06-01T00:00:00Z, inside every fixture certificate's validity period.
const WITHIN: Instant = Instant::from_unix_seconds(1_780_272_000);

/// 2027-06-01T00:00:00Z — past [`fixtures::SIGNER`]'s `notAfter` and inside its issuer's.
const AFTER_THE_SIGNER_EXPIRED: Instant = Instant::from_unix_seconds(1_811_808_000);

/// 2025-06-01T00:00:00Z, before every fixture certificate's `notBefore`.
const BEFORE_ANY_OF_THEM: Instant = Instant::from_unix_seconds(1_748_736_000);

/// Hexadecimal to bytes, as `x509`'s fixtures spell it.
fn hex(text: &str) -> Vec<u8> {
    text.as_bytes()
        .chunks(2)
        .filter_map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

/// A certificate out of a fixture, panicking with the fixture's name where it will not parse.
fn certificate(bytes: &[u8]) -> Certificate<'_> {
    parse(bytes).expect("a fixture certificate this tree issued parses")
}

pub(crate) mod fixtures {
    /// The trust anchor of the fixture hierarchy: a self-signed CA, 2026 to 2036.
    ///
    /// Built once with `openssl` and pasted in, on the footing `crate::x509_fixtures` states:
    /// these are **test vectors rather than oracles**. RFC 5280 defines the structure and section
    /// 6.1 the algorithm, and what a vector pins is that this tree walks and computes them. No
    /// corpus document can stand in — a positive path validation needs a hierarchy whose *private*
    /// keys somebody here held, and the certificates in the corpus's signatures are real ones
    /// nobody here can issue under.
    pub(crate) const ROOT: &str = "\
        30820306308201eea003020102021470871fda503ba52cebf609b193a5742a90\
        a86b02300d06092a864886f70d01010b0500301b3119301706035504030c1071\
        756f727261207465737420726f6f74301e170d3236303130313030303030305a\
        170d3336303130313030303030305a301b3119301706035504030c1071756f72\
        7261207465737420726f6f7430820122300d06092a864886f70d010101050003\
        82010f003082010a0282010100c674b42054e8a690c47751c122315dfaa2363b\
        46ec3e35cad492d7ce965cdb90e7ff36cdcac21ef22b821d4077a3636c27f57d\
        2507ec3d08ed494383bfc5fb7285c440a7eb9b95d92e122fad743e78eab8105f\
        d4c6969330b7c2f6369408e61252936912fbbecb6092d00c107848f9de60948c\
        ad3a52b8391266668803119393348f60e1e49e34c3e0ad4356079bc07966c2c8\
        42dd4889ea3ca9a2f69966f391f7f4fe42a6abe93b40d71ae9de871a19834f0d\
        c0c98ab93c87b5ab4f1d8e287a043b687870e2738405fb634e32efe845fa8522\
        bec84ea28b8774ed3a3be2c022aceaeba2dc220287ea3347a9bfd9be06a0fd95\
        82bc5519f7f7f68f07f95aa07f0203010001a3423040300f0603551d130101ff\
        040530030101ff300e0603551d0f0101ff040403020106301d0603551d0e0416\
        0414ff1994173b886516adc9392824711115acd878ab300d06092a864886f70d\
        01010b050003820101004a2e20ba34acbe2f9b32bb065be7be5a450bc7581404\
        07ae9aaf2c193c41ec415b5ce2529e0e8c46373e480900de14aa37f2425dff19\
        fc748db98877fc0030bc7bf41a20f8518cb58f6610dea613c2fb93865a2e70fc\
        87775ffb31561b487529223a726716f01dc9258ba0ded5eeae9f8c30c32e9fd8\
        833375a54b9663cdf4d0edaef4b7f0661594a53ea3e591ec7d0f29c205ce21f7\
        750e3668e0df76fa1dc60040d710a8833dc5118926cbe86c77129b27452f065d\
        7a2b858f2b25016e7d7fd7602350e4e1ecafc509fb505b9fcfb87c549e64af75\
        39e770979c65bc80a860cc87b71bbeb3f353e9fad5c17a7a009e55b1569ee3dc\
        5cc5e674a65ee35e5e13";

    /// A CA issued by [`ROOT`], `pathLenConstraint` 0, `keyCertSign` asserted.
    pub(crate) const INTERMEDIATE: &str = "\
        308203323082021aa00302010202144155d6fc8b62c46b802c029c0f9b469b10\
        49c579300d06092a864886f70d01010b0500301b3119301706035504030c1071\
        756f727261207465737420726f6f74301e170d3236303130313030303030305a\
        170d3336303130313030303030305a30233121301f06035504030c1871756f72\
        7261207465737420696e7465726d65646961746530820122300d06092a864886\
        f70d01010105000382010f003082010a0282010100b90e77a84485ce8a3d2c3d\
        7a85341dcb8a8cc46ed2417dde95990de9396a5d6fecb58fe088995b43e49b68\
        1e936f83458e40470ff38d4b40a6e951f354dbe5f853d407c48116c7392612a0\
        5a6969c95e676e86af52c71897ec9f867c792b332594761ad9168c90e4b57dc9\
        c136e0c8f0dd5d3a8af0a25fdae08670b0acc7c4f08c475f62f8d2bb790452d4\
        6240dd892307266fd0cb8bd5f25f058f06c5672e23949b23d5d688078675c1ff\
        542ac4c113a047f40f523f273d68dee0916d1bc86ecf89949171788ab7a354e6\
        49eac2c2daf06bf094796b32f69ee27e3838857bdf3e652e94448aaca3ed47ed\
        20b54c80b0e62128825c2787790ff806efc1b6c8db0203010001a36630643012\
        0603551d130101ff040830060101ff020100300e0603551d0f0101ff04040302\
        0106301d0603551d0e0416041477cc24d2bc83e87ebe82315d66abd565a41bf5\
        5f301f0603551d23041830168014ff1994173b886516adc9392824711115acd8\
        78ab300d06092a864886f70d01010b05000382010100b17e206ec169a00332be\
        bbba20b3128c33f7e263e5f1968355c5b70b4ae98fc9f4ea5b5085d4442c781b\
        7bef2b2358ce3c785039f3e9e2d94c933d6f72ab7600587d66e2fdaaee8911cd\
        ea04a68d4efc2701a8b2e99410e014b5aa233ff455a71b08e5db96ada883bc21\
        2a774113fbe331bcfeb14cb93cd9bb05dd87397b870dced129549965840d49c3\
        c1441e01e3654543eaa44a8155a5f0c7a0b6933c383630dc5d97518204087b7c\
        e7a5eec3acda8f04e930a084c3ac9219841eb95702bc3103f889bc596d185f05\
        499958049c5e84536d518693f43752cddb54ad79a4de7c5d30af47302c6b9ab7\
        f3c13544555b71a8f44a4bdccceda61bdf55c3a8806d";

    /// An end-entity certificate issued by [`INTERMEDIATE`], 2026 to **2027**.
    ///
    /// The narrower validity window is deliberate: it is what makes
    /// `a_path_outside_the_validity_period_is_refused` a test of RFC 5280 section 6.1.3 (a)(2)
    /// on one certificate of a path rather than on all of them.
    pub(crate) const SIGNER: &str = "\
        3082032e30820216a00302010202142098d48ac135f5264c4317afd4dd554de2\
        d88312300d06092a864886f70d01010b050030233121301f06035504030c1871\
        756f727261207465737420696e7465726d656469617465301e170d3236303130\
        313030303030305a170d3237303130313030303030305a301d311b3019060355\
        04030c1271756f7272612074657374207369676e657230820122300d06092a86\
        4886f70d01010105000382010f003082010a0282010100bac37188c6fa919a49\
        c2cd8c8929b79b0a8da88aab078ff0c5927ca2d97f0f85cf037079853256e9f6\
        8f8a85b316e18c736a99689d986dbe9c935840498b414ae3e61436c32b04452f\
        ea6cd2be234db866c3557fabd3e708c2c5abe557bbcbebd07dddc81b880366c6\
        83f3667d6c324ba84e69e50d7fb88ee9b995d8693bdfa1ed2f1621100e2a449d\
        8920b5bd170d0484979513c1c26c10792cebf7d4910cad2735d7af8c2d117e05\
        422d4d8d87ae9d34432df265805440191ac3b160e190e62cf705b52bb164ed2d\
        e37774d826756577bed49523167ea00edaa7d86ef6806976aad7f850b530a3ed\
        23ec1736b538c2415d8da2338b845eaf210396e72a5fe50203010001a360305e\
        300c0603551d130101ff04023000300e0603551d0f0101ff0404030206c0301d\
        0603551d0e04160414a5971f9142fda632e595545a0803cad92c771837301f06\
        03551d2304183016801477cc24d2bc83e87ebe82315d66abd565a41bf55f300d\
        06092a864886f70d01010b0500038201010085f224610fe597b19d2fbf560f77\
        b51f5e4be0fee3ce66676cbcc589e04ba7a6aa66da3e3779832931e99b47d0d0\
        6c829858cd9a1699f16997386b6c65711afe999bfca97695f77f6986dac4971e\
        01c5b1e1131d31cb9d4c1e589387a534358c715135f85b0132667bb0f5dce47d\
        c94c624e54e964ff91a609d1a2a6749c17b8171ed33fa9edfe009531ab34da82\
        d38f6d8b7f83dbb1829ce6cf447e1374a9f205154372b6fa2235e56b52e5baeb\
        b206199dcdbbac0d45d1171a7c7678fb98a08a994550125fa7769f4544292f3f\
        d681a96afac676ab2272582cd64259a65b1dd0852f4f47e542f6f52aa62d45e9\
        87de04d59028917e4cfe891e174ce86dfddb";

    /// The same end-entity key, with a critical extension nobody recognises.
    ///
    /// `1.3.6.1.4.1.99999.1`, in a private enterprise arc that assigns nothing, marked critical.
    /// RFC 5280 section 4.2's `MUST` is what this fixture exists to exercise.
    pub(super) const SIGNER_CRITICAL: &str = "\
        308203433082022ba00302010202146854c1534929998ffe9e828b91db37e828\
        1a1375300d06092a864886f70d01010b050030233121301f06035504030c1871\
        756f727261207465737420696e7465726d656469617465301e170d3236303130\
        313030303030305a170d3237303130313030303030305a301d311b3019060355\
        04030c1271756f7272612074657374207369676e657230820122300d06092a86\
        4886f70d01010105000382010f003082010a0282010100bac37188c6fa919a49\
        c2cd8c8929b79b0a8da88aab078ff0c5927ca2d97f0f85cf037079853256e9f6\
        8f8a85b316e18c736a99689d986dbe9c935840498b414ae3e61436c32b04452f\
        ea6cd2be234db866c3557fabd3e708c2c5abe557bbcbebd07dddc81b880366c6\
        83f3667d6c324ba84e69e50d7fb88ee9b995d8693bdfa1ed2f1621100e2a449d\
        8920b5bd170d0484979513c1c26c10792cebf7d4910cad2735d7af8c2d117e05\
        422d4d8d87ae9d34432df265805440191ac3b160e190e62cf705b52bb164ed2d\
        e37774d826756577bed49523167ea00edaa7d86ef6806976aad7f850b530a3ed\
        23ec1736b538c2415d8da2338b845eaf210396e72a5fe50203010001a3753073\
        300c0603551d130101ff04023000300e0603551d0f0101ff0404030207803013\
        06092b06010401868d1f010101ff04030101ff301d0603551d0e04160414a597\
        1f9142fda632e595545a0803cad92c771837301f0603551d2304183016801477\
        cc24d2bc83e87ebe82315d66abd565a41bf55f300d06092a864886f70d01010b\
        05000382010100a9327ee43c6699c0d771392f7e944258a8f00c10779338d440\
        59bba05b5910d5de9da62f12b09cef9684d312d718c576dbc1cfbb56ba65d293\
        3419c28a4e056bd1a002232310e7f13d080724feae032df64c71a089a730a965\
        92af558f1d9d496bbbb337204ec7744485d1a19ba6c473580df023e3d5e142a8\
        b50f6947c0a6b7a654f8b3d116fc731ec577acaaabdb5e42a5ee5fbeb55e55fe\
        1b37438d20d6f661e309da5854079e00a77cfcc7d8c526a6698b11e46047b39f\
        4dd962f640290ddf0807ef879296f4ac68f5b5743c3800740edae040bb31f609\
        4a02a5a5111018f46ad35b81166c39a117ab262d1d71e30f5c58a709ad231503\
        06d9d5c7bc9e25";

    /// A certificate issued by [`ROOT`] that states `basicConstraints` with `cA` **false**.
    pub(super) const NOT_A_CA: &str = "\
        3082031c30820204a003020102021437fa45736da09ddfff24d2bbb4f2a4f044\
        ba7eb0300d06092a864886f70d01010b0500301b3119301706035504030c1071\
        756f727261207465737420726f6f74301e170d3236303130313030303030305a\
        170d3336303130313030303030305a30233121301f06035504030c1871756f72\
        7261207465737420696e7465726d65646961746530820122300d06092a864886\
        f70d01010105000382010f003082010a0282010100b90e77a84485ce8a3d2c3d\
        7a85341dcb8a8cc46ed2417dde95990de9396a5d6fecb58fe088995b43e49b68\
        1e936f83458e40470ff38d4b40a6e951f354dbe5f853d407c48116c7392612a0\
        5a6969c95e676e86af52c71897ec9f867c792b332594761ad9168c90e4b57dc9\
        c136e0c8f0dd5d3a8af0a25fdae08670b0acc7c4f08c475f62f8d2bb790452d4\
        6240dd892307266fd0cb8bd5f25f058f06c5672e23949b23d5d688078675c1ff\
        542ac4c113a047f40f523f273d68dee0916d1bc86ecf89949171788ab7a354e6\
        49eac2c2daf06bf094796b32f69ee27e3838857bdf3e652e94448aaca3ed47ed\
        20b54c80b0e62128825c2787790ff806efc1b6c8db0203010001a350304e300c\
        0603551d130101ff04023000301d0603551d0e0416041477cc24d2bc83e87ebe\
        82315d66abd565a41bf55f301f0603551d23041830168014ff1994173b886516\
        adc9392824711115acd878ab300d06092a864886f70d01010b05000382010100\
        76836e4a4db6d0421002c59654d89121f23045b08d7e2eedb7faf96500d5355e\
        c178223e8bf719b5856a1ad9702ad46b292961e0c2ac7afca1f9860de98d2a03\
        7c17c83c3db14222136605a28791e18e328354a3f5e301e40116e4f27cacf22c\
        a5acd44e6ad370209fdc5f69ab90f27623d44a62eb2146d763e98088a53b1426\
        008bb900523671a98f6e924509adf582abcb3b98abb71f8e8d69e65b5155c6b6\
        cba2d160443414bd38bfb1be16440624315f1ce4dacc73dbc6dcc7d1e914ab91\
        82994a24b2f320406cf1e3034f6612c47c6b49b2cb29096d0689e0da671da918\
        3ffa0a6f176a21836c38f0797b60159f688207a8900cc69a5a2bbaca37e48d3d";

    /// An end-entity certificate [`NOT_A_CA`] nevertheless signed — RFC 5280 section 6.1.4 (k).
    pub(super) const NOT_A_CA_SIGNER: &str = "\
        3082032e30820216a003020102021420c81f9208e90e0f5665fd17176ec94268\
        62131b300d06092a864886f70d01010b050030233121301f06035504030c1871\
        756f727261207465737420696e7465726d656469617465301e170d3236303130\
        313030303030305a170d3237303130313030303030305a301d311b3019060355\
        04030c1271756f7272612074657374207369676e657230820122300d06092a86\
        4886f70d01010105000382010f003082010a0282010100bac37188c6fa919a49\
        c2cd8c8929b79b0a8da88aab078ff0c5927ca2d97f0f85cf037079853256e9f6\
        8f8a85b316e18c736a99689d986dbe9c935840498b414ae3e61436c32b04452f\
        ea6cd2be234db866c3557fabd3e708c2c5abe557bbcbebd07dddc81b880366c6\
        83f3667d6c324ba84e69e50d7fb88ee9b995d8693bdfa1ed2f1621100e2a449d\
        8920b5bd170d0484979513c1c26c10792cebf7d4910cad2735d7af8c2d117e05\
        422d4d8d87ae9d34432df265805440191ac3b160e190e62cf705b52bb164ed2d\
        e37774d826756577bed49523167ea00edaa7d86ef6806976aad7f850b530a3ed\
        23ec1736b538c2415d8da2338b845eaf210396e72a5fe50203010001a360305e\
        300c0603551d130101ff04023000300e0603551d0f0101ff040403020780301d\
        0603551d0e04160414a5971f9142fda632e595545a0803cad92c771837301f06\
        03551d2304183016801477cc24d2bc83e87ebe82315d66abd565a41bf55f300d\
        06092a864886f70d01010b05000382010100b2889d798a0e2638c1ff19bdfed9\
        1184436534b36b51a4ef533e58276bdaf923e0b7d82afa4622a7060c1d5861d0\
        df9c5c25b0ff77c1bf43de2567bdfb82114f6a564bea0cb4256b2576f8690fa3\
        86d716bcfe133b72bbc3c7b60b578b5cb1f4eec0f22a54a8e5f213baf3011bd5\
        ae60bdfbacc58bfc0a2bdb4ad3c24c9eaa23fdae41cb409758a594c084a608dc\
        e82130f867a685a7aa49ce2a683eb8f6b0ddd1023ed78b1f576f202e36044544\
        28b58609dec8b5eb06806e6ce8f858f2cc97037b1729b8baa12f477e7199dd80\
        38f791c9689db833ff7434763d31e253fae352d0400889920dab321a3b5c00fa\
        b0d3111e0d8839ab871d3dfa5a672e38ebca";

    /// A CA issued by [`ROOT`] whose `keyUsage` omits `keyCertSign`.
    pub(super) const NO_CERT_SIGN: &str = "\
        3082032f30820217a00302010202142920acfc26facdeb1f2b177b27202fe6a7\
        24f8ba300d06092a864886f70d01010b0500301b3119301706035504030c1071\
        756f727261207465737420726f6f74301e170d3236303130313030303030305a\
        170d3336303130313030303030305a30233121301f06035504030c1871756f72\
        7261207465737420696e7465726d65646961746530820122300d06092a864886\
        f70d01010105000382010f003082010a0282010100b90e77a84485ce8a3d2c3d\
        7a85341dcb8a8cc46ed2417dde95990de9396a5d6fecb58fe088995b43e49b68\
        1e936f83458e40470ff38d4b40a6e951f354dbe5f853d407c48116c7392612a0\
        5a6969c95e676e86af52c71897ec9f867c792b332594761ad9168c90e4b57dc9\
        c136e0c8f0dd5d3a8af0a25fdae08670b0acc7c4f08c475f62f8d2bb790452d4\
        6240dd892307266fd0cb8bd5f25f058f06c5672e23949b23d5d688078675c1ff\
        542ac4c113a047f40f523f273d68dee0916d1bc86ecf89949171788ab7a354e6\
        49eac2c2daf06bf094796b32f69ee27e3838857bdf3e652e94448aaca3ed47ed\
        20b54c80b0e62128825c2787790ff806efc1b6c8db0203010001a3633061300f\
        0603551d130101ff040530030101ff300e0603551d0f0101ff04040302018230\
        1d0603551d0e0416041477cc24d2bc83e87ebe82315d66abd565a41bf55f301f\
        0603551d23041830168014ff1994173b886516adc9392824711115acd878ab30\
        0d06092a864886f70d01010b050003820101000fc2e3661932b62aafc2024820\
        c4a06881a0815c7f2f8a1769cddea50d28ad0da093817a3edae7330aba09d50e\
        6ac6d658c756aa1bc7e7eb91c2c87ced9633e3a00604311b55012c5ecccc5186\
        5b0eeae5bb6a326fc69860711cf816acdc7c439d34f72afde0c0c570f0b72fef\
        81085f8fa15366c010ebbfd3fe6760b8fb1dc0b8fedb84e738631321b9afc6bd\
        76babf202e583938644048af238dae9b412b0f1ec8e85c8333b3a0600b0b02d0\
        035f00996a8d8dcd70f5fe3144dd5417c048864ba14a1878387bdeda1d0f1770\
        e87e733d21578d33c0e65827b1181660475752fe243d9d9dc3785329fd9f2262\
        8f5b4cd7ba1e0e9cd6fddbd5ab8a587d881eda";

    /// An end-entity certificate [`NO_CERT_SIGN`] signed — RFC 5280 section 6.1.4 (n).
    pub(super) const NO_CERT_SIGN_SIGNER: &str = "\
        3082032e30820216a0030201020214470fa0b3b1e91002e22f34ed1bbaf3491a\
        fd7cb4300d06092a864886f70d01010b050030233121301f06035504030c1871\
        756f727261207465737420696e7465726d656469617465301e170d3236303130\
        313030303030305a170d3237303130313030303030305a301d311b3019060355\
        04030c1271756f7272612074657374207369676e657230820122300d06092a86\
        4886f70d01010105000382010f003082010a0282010100bac37188c6fa919a49\
        c2cd8c8929b79b0a8da88aab078ff0c5927ca2d97f0f85cf037079853256e9f6\
        8f8a85b316e18c736a99689d986dbe9c935840498b414ae3e61436c32b04452f\
        ea6cd2be234db866c3557fabd3e708c2c5abe557bbcbebd07dddc81b880366c6\
        83f3667d6c324ba84e69e50d7fb88ee9b995d8693bdfa1ed2f1621100e2a449d\
        8920b5bd170d0484979513c1c26c10792cebf7d4910cad2735d7af8c2d117e05\
        422d4d8d87ae9d34432df265805440191ac3b160e190e62cf705b52bb164ed2d\
        e37774d826756577bed49523167ea00edaa7d86ef6806976aad7f850b530a3ed\
        23ec1736b538c2415d8da2338b845eaf210396e72a5fe50203010001a360305e\
        300c0603551d130101ff04023000300e0603551d0f0101ff040403020780301d\
        0603551d0e04160414a5971f9142fda632e595545a0803cad92c771837301f06\
        03551d2304183016801477cc24d2bc83e87ebe82315d66abd565a41bf55f300d\
        06092a864886f70d01010b05000382010100b361fa68d846f56be93c079ac8a9\
        cbeb2d2fc4ff9a7af38c9ad1f00a3d28878bef58e82de01501920b3060e2fe21\
        c4fe7cdcc87dfa7451a3f778428f2d5e4381adc0e3d14fc2cf20fe9e907b8552\
        f8d79045674d07cefa60a4598932cbd251b3f3878e66b01adc94483af34c326b\
        a345fb27090b3c64580c6ee44037c8cc094e7a5211286fc4d35d05194e38cf25\
        055d095d52395bba9af11185da4e7fa112ab26168080dddf5160fb7e6f9d9917\
        d9d264b8ffd6cc9710ec13276f6e6eddeb3fa7eb1a14c708215ce550ec202bda\
        3142e01c29650e02bbb78ce892031620a3f52b4620fdba365cf70ab0967dcd0e\
        cdbe0e554e16fdf65995147dc9f5e2193f43";

    /// A CA issued by [`INTERMEDIATE`], which states `pathLenConstraint` 0.
    pub(super) const DEEP: &str = "\
        3082032f30820217a003020102021409f2dfb158a6738b0974e6d4f21c34abc4\
        74d458300d06092a864886f70d01010b050030233121301f06035504030c1871\
        756f727261207465737420696e7465726d656469617465301e170d3236303130\
        313030303030305a170d3336303130313030303030305a301b31193017060355\
        04030c1071756f7272612074657374206465657030820122300d06092a864886\
        f70d01010105000382010f003082010a0282010100c700ee1ed4e238a497b42d\
        feb6618dbf2140f97e33ae49ad5d37864b895ccb619ed740534fa33a32c95edb\
        fe84f9953ef0d2e8b6a41c861266e2395a1e96413df81b114122dfe4388f2d56\
        66dab1bbbdc5ec84562cad756fbbe35a9d15b7c23617162885d6ece286a8aae7\
        7775938897fedb0288803e9baba6c39e5775687740a6051071297bc5eff26510\
        f2642220ba4c2b7fa38ea3246b69c975835281c678ddc159a6e20fee02b4fbde\
        2994c5de6c173dd21c8ba3550479951324fd0f9908dcf58ddfecc6c36f0deb1a\
        31126b4429909fed47c1c7cd1c729ca191a42b73dba588779796bb3ffbd5f549\
        88c6ab3b911fd1d42c4646362cd8edd1856ebf4fad0203010001a3633061300f\
        0603551d130101ff040530030101ff300e0603551d0f0101ff04040302020430\
        1d0603551d0e04160414e83f98f5e7b1a9d87f9777c8cc8e9e2643c89059301f\
        0603551d2304183016801477cc24d2bc83e87ebe82315d66abd565a41bf55f30\
        0d06092a864886f70d01010b050003820101009ef7ab4e98e266b5cc62c62357\
        cd7ae85e26468baf5fa20b1cf8300e2c90692c0ed5e4cff30df77dbb325df518\
        6a40c8acbb582f821cfede2bf21b18f478c914f662dbef88545135bb87986626\
        782e25439ca9b43a900e8de94d1190ed4ae98b30804b1da2a002f2728b0af847\
        7ae2507db1d65673a45d7e32e41ce0bac009bf591c69454ae522147179489cd6\
        d72f070833be9b88a04835ff5727e44672e9891ce38c5f26a923cdaf7141709a\
        0447675969674f4e2a09f8c5f90d920d659854d9d83db7c501996660a90aeb4d\
        ce64d88f87db3aad3157bcc228458caa674aa9ccef2d76c07ceeb351e78dec3c\
        6dd2992d366abfafb2f9e3eb5d3e30d1a6a3d5";

    /// An end-entity certificate issued by [`DEEP`] — one certificate past what
    /// [`INTERMEDIATE`]'s `pathLenConstraint` permits, so RFC 5280 section 6.1.4 (l) refuses it.
    pub(super) const DEEP_SIGNER: &str = "\
        308203263082020ea0030201020214553e70e8fd1d04469c7ad9332f1272c43b\
        19bcdb300d06092a864886f70d01010b0500301b3119301706035504030c1071\
        756f72726120746573742064656570301e170d3236303130313030303030305a\
        170d3237303130313030303030305a301d311b301906035504030c1271756f72\
        72612074657374207369676e657230820122300d06092a864886f70d01010105\
        000382010f003082010a0282010100bac37188c6fa919a49c2cd8c8929b79b0a\
        8da88aab078ff0c5927ca2d97f0f85cf037079853256e9f68f8a85b316e18c73\
        6a99689d986dbe9c935840498b414ae3e61436c32b04452fea6cd2be234db866\
        c3557fabd3e708c2c5abe557bbcbebd07dddc81b880366c683f3667d6c324ba8\
        4e69e50d7fb88ee9b995d8693bdfa1ed2f1621100e2a449d8920b5bd170d0484\
        979513c1c26c10792cebf7d4910cad2735d7af8c2d117e05422d4d8d87ae9d34\
        432df265805440191ac3b160e190e62cf705b52bb164ed2de37774d826756577\
        bed49523167ea00edaa7d86ef6806976aad7f850b530a3ed23ec1736b538c241\
        5d8da2338b845eaf210396e72a5fe50203010001a360305e300c0603551d1301\
        01ff04023000300e0603551d0f0101ff040403020780301d0603551d0e041604\
        14a5971f9142fda632e595545a0803cad92c771837301f0603551d2304183016\
        8014e83f98f5e7b1a9d87f9777c8cc8e9e2643c89059300d06092a864886f70d\
        01010b050003820101007420a40b0b4606d125d103bd11845329f8022716dfbe\
        b7aa06107f0c441990bd78ae4dc4602069e658b0fd22d13504eb283b0d4c9a92\
        f74f395287546b75feca7f04678b81528e76f0c12aa7e46c8cbae30689bf0bd1\
        61d0b11b2cd999c7122032ee42414ec7a129f67b39bb0511d9b982f3dcd6364e\
        3cd08d9def962e7c530267e4b7de0e5f9f38f9e2ea2752afa586a1f26f070a09\
        9047263bbc5315eba8c458f028f5448f9c24f576e5ad8e53d7b9f0dfa69b145c\
        b24cdca93757d123e085b7be9d4db8aacb0a7e6cb8ab2c0abad46fb6a645d3c8\
        4566211221c88367dc14c4a551a8de2f071e3ecdf7d68aa7cf32198ee9dc4fd4\
        608f6568306bb7309fa6";
}

#[test]
fn a_chain_to_a_supplied_anchor_validates() {
    let (root, mid, leaf) = (
        hex(fixtures::ROOT),
        hex(fixtures::INTERMEDIATE),
        hex(fixtures::SIGNER),
    );
    let (root, mid, leaf) = (certificate(&root), certificate(&mid), certificate(&leaf));
    let anchors = TrustAnchors::of(&[root]);
    // The keys are carried target first, the intermediate's padding read from the signer's
    // certificate, which the intermediate's key signed (ADR 2928).
    let keys = vec![
        CertifiedKey::of(&leaf, None),
        CertifiedKey::of(&mid, Some(leaf.signature_algorithm)),
    ];
    assert_eq!(
        validate(&leaf, &[mid], &anchors, &Material::none(), WITHIN),
        Trust::Anchored {
            length: 2,
            each: Vec::new(),
            revocation: Revocation::NotChecked,
            keys,
            responders: Vec::new(),
            revocation_issued: None,
            revocation_issuer: None,
        },
        "the signer and its one intermediate are RFC 5280 section 6.1's certificates 1 and 2"
    );
}

#[test]
fn an_anchored_path_asked_with_no_material_says_nothing_about_revocation() {
    let (root, mid, leaf) = (
        hex(fixtures::ROOT),
        hex(fixtures::INTERMEDIATE),
        hex(fixtures::SIGNER),
    );
    let anchors = TrustAnchors::of(&[certificate(&root)]);
    let Trust::Anchored { revocation, .. } = validate(
        &certificate(&leaf),
        &[certificate(&mid)],
        &anchors,
        &Material::none(),
        WITHIN,
    ) else {
        panic!("the fixture chain validates");
    };
    // RFC 5280 section 6.1.3 (a)(3) is answered from §12.8.4's material and there is none here, so
    // the one thing this assertion is for is that the success value says *that* rather than
    // something reassuring. `Revocation::Good` appearing here is the defect it exists to catch.
    assert_eq!(revocation, Revocation::NotChecked);
}

#[test]
fn with_no_anchor_there_is_no_question_to_answer() {
    let (mid, leaf) = (hex(fixtures::INTERMEDIATE), hex(fixtures::SIGNER));
    assert_eq!(
        validate(
            &certificate(&leaf),
            &[certificate(&mid)],
            &TrustAnchors::none(),
            &Material::none(),
            WITHIN,
        ),
        Trust::NoAnchorSupplied,
        "the default state of this program, and not a defect in the document"
    );
}

#[test]
fn an_anchor_that_issued_nothing_here_yields_no_path() {
    let (mid, leaf) = (hex(fixtures::INTERMEDIATE), hex(fixtures::SIGNER));
    let leaf = certificate(&leaf);
    // The signer's *own* subject as an anchor name: a set of one that no certificate in the
    // hierarchy was issued by, which is the shape of a host supplying the wrong store.
    let mut anchors = TrustAnchors::none();
    anchors.push(TrustAnchor::of(&leaf));
    assert_eq!(
        validate(
            &leaf,
            &[certificate(&mid)],
            &anchors,
            &Material::none(),
            WITHIN
        ),
        Trust::NoPathToAnyAnchor { examined: 0 },
        "nothing was validated because no prospective path ever reached an anchor"
    );
}

#[test]
fn the_intermediate_is_needed_and_its_absence_is_not_a_refusal() {
    let (root, leaf) = (hex(fixtures::ROOT), hex(fixtures::SIGNER));
    let anchors = TrustAnchors::of(&[certificate(&root)]);
    assert_eq!(
        validate(
            &certificate(&leaf),
            &[],
            &anchors,
            &Material::none(),
            WITHIN
        ),
        Trust::NoPathToAnyAnchor { examined: 0 },
        "a file that carries too few certificates says so as a missing path, not as a bad one"
    );
}

#[test]
fn one_turned_bit_in_an_intermediates_signature_breaks_the_path() {
    let (root, leaf) = (hex(fixtures::ROOT), hex(fixtures::SIGNER));
    let mut mid = hex(fixtures::INTERMEDIATE);
    // The last octet of the certificate is the last octet of `signatureValue`, which is the
    // issuer's RSA signature over the `tbsCertificate`. This is the calibration the positive test
    // above needs: with the bit as issued the chain validates, and with it turned over it does
    // not, so the verification is doing the work rather than the name comparison alone.
    let last = mid.len().saturating_sub(1);
    mid[last] ^= 0x01;
    let anchors = TrustAnchors::of(&[certificate(&root)]);
    assert_eq!(
        validate(
            &certificate(&leaf),
            &[certificate(&mid)],
            &anchors,
            &Material::none(),
            WITHIN
        ),
        Trust::Refused {
            refusal: PathRefusal::SignatureNotUnderIssuersKey,
            examined: 1,
        },
        "RFC 5280 section 6.1.3 (a)(1) is what fails, and it fails loudly — on the first \
         certificate the walk looks at, because section 6.1 numbers them from the anchor down"
    );
}

#[test]
fn a_path_outside_the_validity_period_is_refused_at_either_end() {
    let (root, mid, leaf) = (
        hex(fixtures::ROOT),
        hex(fixtures::INTERMEDIATE),
        hex(fixtures::SIGNER),
    );
    let anchors = TrustAnchors::of(&[certificate(&root)]);
    // Section 6.1.3 (a)(2), "[t]he certificate validity period includes the current time", asked
    // at two instants the fixture chain is not current at. The later one is inside the
    // intermediate's period and outside the signer's, so it is the *target* that fails; the
    // earlier one is outside both.
    // The counts are the clause's order rather than a recorded output: the walk processes the
    // intermediate first, so at the later instant it passes and the signer is the second
    // certificate looked at, while at the earlier one the intermediate itself is already not
    // current and the walk stops at the first.
    for (at, examined, when) in [
        (AFTER_THE_SIGNER_EXPIRED, 2, "after the signer expired"),
        (BEFORE_ANY_OF_THEM, 1, "before any of them began"),
    ] {
        assert_eq!(
            validate(
                &certificate(&leaf),
                &[certificate(&mid)],
                &anchors,
                &Material::none(),
                at
            ),
            Trust::Refused {
                refusal: PathRefusal::NotCurrent,
                examined,
            },
            "a path validated {when} is not current"
        );
    }
}

/// **The instant is the input that decides, and a time-stamp is what may move it** (trap 13).
///
/// ETSI EN 319 102-1 clause 5.5.4's best-signature-time in one arrangement, with everything but the
/// instant held still: the fixture signer is current from 2026 to 2027, the reader's clock is
/// 2027-06-01 and a token proves the signature existed on 2026-06-01. At the clock the path is
/// refused by RFC 5280 section 6.1.3 (a)(2); at the instant the token proved, the same path, the
/// same certificates and the same anchor validate. The control is the second half: with no token
/// nothing moves the instant, and the refusal stands.
#[test]
fn a_certificate_expired_at_the_clock_validates_at_an_instant_a_token_proved() {
    use crate::verdict::{BestSignatureTime, Proof};

    let (root, mid, leaf) = (
        hex(fixtures::ROOT),
        hex(fixtures::INTERMEDIATE),
        hex(fixtures::SIGNER),
    );
    let anchors = TrustAnchors::of(&[certificate(&root)]);
    let path = |when: BestSignatureTime| {
        validate(
            &certificate(&leaf),
            &[certificate(&mid)],
            &anchors,
            &Material::none(),
            when.at(),
        )
    };

    let unproven = BestSignatureTime::now(AFTER_THE_SIGNER_EXPIRED);
    assert!(!unproven.is_proven());
    assert_eq!(
        path(unproven),
        Trust::Refused {
            refusal: PathRefusal::NotCurrent,
            examined: 2,
        },
        "with nothing proving an earlier moment the certificate is simply expired"
    );

    let proven = unproven.proven_at(WITHIN, Proof::ADocumentTimestamp);
    assert!(proven.is_proven());
    assert_eq!(proven.at(), WITHIN);
    assert!(
        matches!(
            path(proven),
            Trust::Anchored {
                length: 2,
                revocation: Revocation::NotChecked,
                ..
            }
        ),
        "a token that proved the signature existed while the certificate was current anchors it"
    );

    // And the instant only ever moves *earlier*: a token stating a moment after the clock proves
    // nothing about the past, so clause 5.5.4 step 3) b)'s comparison leaves the clock in place.
    let later = unproven.proven_at(
        Instant::from_unix_seconds(
            AFTER_THE_SIGNER_EXPIRED
                .unix_seconds()
                .saturating_add(86_400),
        ),
        Proof::ThisSignaturesTimestampAttribute,
    );
    assert_eq!(later, unproven);
}

#[test]
fn a_critical_extension_this_reader_does_not_know_is_a_refusal() {
    let (root, mid, leaf) = (
        hex(fixtures::ROOT),
        hex(fixtures::INTERMEDIATE),
        hex(fixtures::SIGNER_CRITICAL),
    );
    let anchors = TrustAnchors::of(&[certificate(&root)]);
    // RFC 5280 section 4.2: "A certificate-using system MUST reject the certificate if it
    // encounters a critical extension it does not recognize". This is also what makes the omitted
    // steps of section 6.1 safe, so the assertion names the identifier rather than only the
    // variant: a refusal that could not say *which* extension would not carry that argument.
    assert_eq!(
        validate(
            &certificate(&leaf),
            &[certificate(&mid)],
            &anchors,
            &Material::none(),
            WITHIN
        ),
        Trust::Refused {
            refusal: PathRefusal::UnrecognisedCriticalExtension("1.3.6.1.4.1.99999.1".to_owned()),
            // The intermediate passes and the signer is the second certificate looked at.
            examined: 2,
        },
    );
}

#[test]
fn a_certificate_that_is_not_a_certification_authority_may_not_sign_one() {
    let (root, mid, leaf) = (
        hex(fixtures::ROOT),
        hex(fixtures::NOT_A_CA),
        hex(fixtures::NOT_A_CA_SIGNER),
    );
    let anchors = TrustAnchors::of(&[certificate(&root)]);
    // Section 6.1.4 (k): "verify that the basicConstraints extension is present and that cA is set
    // to TRUE". Everything else about this chain is in order — the signatures verify, the dates
    // are current — so the `cA FALSE` is the only thing that can produce this answer.
    assert_eq!(
        validate(
            &certificate(&leaf),
            &[certificate(&mid)],
            &anchors,
            &Material::none(),
            WITHIN
        ),
        Trust::Refused {
            refusal: PathRefusal::NotACertificationAuthority,
            // Refused while preparing for the certificate below it, so one was looked at.
            examined: 1,
        },
    );
}

/// A self-signed P-256 CA, 2026 to 2036, asserting `keyCertSign` and `cRLSign`: the anchor of
/// [`KEY_ENCIPHERMENT_ONLY`] alone. Built once with Python's `cryptography` and pasted in, a test
/// vector on the same footing as [`fixtures`]'.
const KEY_USAGE_ROOT: &str = "\
        308201553081fda003020102020101300a06082a8648ce3d0403023021311f301d06035504030c164b65792075736167\
        65206669787475726520726f6f74301e170d3236303130313030303030305a170d3336303130313030303030305a3021\
        311f301d06035504030c164b6579207573616765206669787475726520726f6f743059301306072a8648ce3d02010608\
        2a8648ce3d0301070342000432289aea9d80c30cfb858f87b7a93f94bd7b9b5570ee86e6802503e9f425b82591bb7ab1\
        5655b13b2a4918f5b162e7f8b4deb8b388af26232fe38e768d567786a326302430120603551d130101ff040830060101\
        ff020100300e0603551d0f0101ff040403020106300a06082a8648ce3d0403020347003044022067f8a9a942236ae596\
        6d614066b5a7353ec1acc203ba1a3372b332bec38d714002205bf4a707730bcc0bcec46265ebf7671d5aeecdeeba7ebe\
        0b39b208faf6874a76";

/// An end-entity certificate issued by [`KEY_USAGE_ROOT`] whose critical `keyUsage` asserts
/// `keyEncipherment` and nothing else.
const KEY_ENCIPHERMENT_ONLY: &str = "\
        3082014f3081f6a003020102020102300a06082a8648ce3d0403023021311f301d06035504030c164b65792075736167\
        65206669787475726520726f6f74301e170d3236303130313030303030305a170d3336303130313030303030305a3020\
        311e301c06035504030c154b657920656e6369706865726d656e74206f6e6c793059301306072a8648ce3d020106082a\
        8648ce3d0301070342000465fc4e51e9a12fe571dd1a7a56d43beeb445ac30dcceaf23cae48226a8009b2786ecfba646\
        3b90904a91f70845dd9bf039126cc1bb89715b0b97d4838ce33853a320301e300c0603551d130101ff04023000300e06\
        03551d0f0101ff040403020520300a06082a8648ce3d040302034800304502200b2837c202299152df8f2f7af9a8a8df\
        a3884ac6a30865ae32cbb457dfbfc250022100ee64d4746023f22eb3af67f819a0d4d21ec87e749ed382175697b78c88\
        37e5af";

/// RFC 5280 section 4.2.1.3: a key whose certificate asserts neither `digitalSignature` nor
/// `nonRepudiation` is not for verifying a document signature, and a document signing purpose
/// refuses it. The same path with no purpose stated is anchored, so the refusal is the purpose's.
#[test]
fn a_key_usage_that_does_not_include_signing_refuses_a_document_signature() {
    let (root, leaf) = (hex(KEY_USAGE_ROOT), hex(KEY_ENCIPHERMENT_ONLY));
    let anchors = TrustAnchors::of(&[certificate(&root)]);
    let leaf = certificate(&leaf);
    let usage = leaf
        .extensions
        .key_usage
        .expect("the fixture states keyUsage");
    assert!(!usage.digital_signature() && !usage.non_repudiation());
    assert!(
        matches!(
            validate(&leaf, &[], &anchors, &Material::none(), WITHIN),
            Trust::Anchored { length: 1, .. }
        ),
        "with no purpose stated the path is anchored"
    );
    assert_eq!(
        validate_for(
            &leaf,
            &[],
            &anchors,
            &Material::none(),
            WITHIN,
            Purpose::DocumentSigning
        ),
        Trust::Refused {
            refusal: PathRefusal::KeyUsageForbidsDocumentSigning,
            examined: 1,
        },
    );
}

/// The signer of [`fixtures`]' hierarchy asserts `digitalSignature`, so a document signing
/// purpose leaves its path as it was.
#[test]
fn a_key_usage_that_includes_signing_admits_a_document_signature() {
    let (root, mid, leaf) = (
        hex(fixtures::ROOT),
        hex(fixtures::INTERMEDIATE),
        hex(fixtures::SIGNER),
    );
    let anchors = TrustAnchors::of(&[certificate(&root)]);
    let others = [certificate(&mid)];
    assert_eq!(
        validate_for(
            &certificate(&leaf),
            &others,
            &anchors,
            &Material::none(),
            WITHIN,
            Purpose::DocumentSigning
        ),
        validate(
            &certificate(&leaf),
            &others,
            &anchors,
            &Material::none(),
            WITHIN
        ),
    );
}

#[test]
fn a_key_usage_that_forbids_signing_certificates_is_obeyed() {
    let (root, mid, leaf) = (
        hex(fixtures::ROOT),
        hex(fixtures::NO_CERT_SIGN),
        hex(fixtures::NO_CERT_SIGN_SIGNER),
    );
    let anchors = TrustAnchors::of(&[certificate(&root)]);
    // Section 6.1.4 (n): "If a key usage extension is present, verify that the keyCertSign bit is
    // set." This certificate asserts `digitalSignature` and `cRLSign` and not that one, which is
    // exactly the case that would pass a reader that looked only at `basicConstraints`.
    assert_eq!(
        validate(
            &certificate(&leaf),
            &[certificate(&mid)],
            &anchors,
            &Material::none(),
            WITHIN
        ),
        Trust::Refused {
            refusal: PathRefusal::KeyUsageForbidsCertificateSigning,
            // Refused at the same step as the case above, and for the other of its two reasons.
            examined: 1,
        },
    );
}

#[test]
fn a_path_longer_than_a_path_length_constraint_permits_is_refused() {
    let (root, mid, deep, leaf) = (
        hex(fixtures::ROOT),
        hex(fixtures::INTERMEDIATE),
        hex(fixtures::DEEP),
        hex(fixtures::DEEP_SIGNER),
    );
    let anchors = TrustAnchors::of(&[certificate(&root)]);
    // Section 6.1.4 (m) lowers `max_path_length` to the intermediate's `pathLenConstraint` of
    // zero, and (l) then refuses the next non-self-issued certificate. Four certificates in the
    // hierarchy and one constraint decide it.
    assert_eq!(
        validate(
            &certificate(&leaf),
            &[certificate(&mid), certificate(&deep)],
            &anchors,
            &Material::none(),
            WITHIN,
        ),
        Trust::Refused {
            refusal: PathRefusal::PathLengthExceeded,
            // The intermediate passes; the CA below it is the second certificate looked at and is
            // one more than its `pathLenConstraint` of zero permits.
            examined: 2,
        },
    );
}

#[test]
fn the_same_certificate_cannot_be_walked_twice() {
    let (root, mid, leaf) = (
        hex(fixtures::ROOT),
        hex(fixtures::INTERMEDIATE),
        hex(fixtures::SIGNER),
    );
    let anchors = TrustAnchors::of(&[certificate(&root)]);
    // RFC 5280 section 6.1: "A certificate MUST NOT appear more than once in a prospective
    // certification path." The same intermediate offered eight times is what a file would carry to
    // make the search do eight times the work; the answer and the count of what was examined are
    // both unchanged by the repetition.
    let repeated: Vec<Certificate<'_>> = std::iter::repeat_n(certificate(&mid), 8).collect();
    assert!(matches!(
        validate(
            &certificate(&leaf),
            &repeated,
            &anchors,
            &Material::none(),
            WITHIN
        ),
        Trust::Anchored {
            length: 2,
            revocation: Revocation::NotChecked,
            ..
        }
    ));
}

#[test]
fn a_self_issued_candidate_no_anchor_names_is_a_cycle_the_search_declines() {
    // A self-issued CA offered as its own issuer would chain forever if nothing bounded it, and
    // the fixture root is exactly that shape: its subject and issuer are one name. Offered as a
    // *candidate*, beside the intermediate, it is a cycle the search has to decline. The only
    // anchor is the leaf itself, whose name no candidate's issuer bears, so no chain of names
    // reaches an anchor, no walk runs and nothing is examined (`MAX_STEPS`' doc). The depth
    // bound itself is judged by
    // `a_path_longer_than_a_path_length_constraint_permits_is_refused` above and by
    // `tests/hostile_paths.rs`.
    let (root, mid, leaf) = (
        hex(fixtures::ROOT),
        hex(fixtures::INTERMEDIATE),
        hex(fixtures::SIGNER),
    );
    let leaf = certificate(&leaf);
    let mut anchors = TrustAnchors::none();
    anchors.push(TrustAnchor::of(&leaf));
    assert_eq!(
        validate(
            &leaf,
            &[certificate(&mid), certificate(&root)],
            &anchors,
            &Material::none(),
            WITHIN,
        ),
        Trust::NoPathToAnyAnchor { examined: 0 },
    );
}

#[test]
fn the_fields_a_path_needs_are_read_off_a_certificate() {
    let bytes = hex(fixtures::INTERMEDIATE);
    let parsed = certificate(&bytes);
    // Everything `trust` asks of `x509`, asserted where it is read rather than only where it is
    // used: a path that failed for want of one of these would otherwise be indistinguishable from
    // a path that failed on its merits.
    assert_eq!(parsed.version, 3, "an X.509 v3 certificate");
    assert!(!parsed.indefinite_lengths, "openssl writes DER");
    let constraints = parsed
        .extensions
        .basic_constraints
        .expect("the intermediate states basicConstraints");
    assert!(constraints.ca, "cA is asserted");
    assert_eq!(constraints.path_len, Some(0), "pathLenConstraint is zero");
    let usage = parsed.extensions.key_usage.expect("it states keyUsage");
    assert!(usage.key_cert_sign() && usage.crl_sign());
    assert!(!usage.digital_signature());
    assert!(parsed.extensions.unrecognised_critical.is_none());
    assert!(!parsed.extensions.truncated);
    assert!(
        parsed.extensions.authority_key_identifier.is_some(),
        "it names its issuer's key"
    );
    let validity = parsed.validity.expect("both instants are readable");
    // 2026-01-01T00:00:00Z and 2036-01-01T00:00:00Z, which is what the fixture was issued with.
    assert_eq!(validity.not_before.unix_seconds(), 1_767_225_600);
    assert_eq!(validity.not_after.unix_seconds(), 2_082_758_400);
    assert!(validity.includes(WITHIN));
    assert!(!validity.includes(BEFORE_ANY_OF_THEM));
}

/// Review 2499's G10: sixty-four certificates no chain of names asks for, listed before the
/// intermediate, as a later `/DSS` may list them. The candidates are chosen by name before
/// [`MAX_CANDIDATES`] applies, so the intermediate is still among them and the path anchors.
#[test]
fn certificates_listed_first_with_other_names_do_not_push_the_issuer_out() {
    let (root, mid, leaf) = (
        hex(fixtures::ROOT),
        hex(fixtures::INTERMEDIATE),
        hex(fixtures::SIGNER),
    );
    let decoys: Vec<Vec<u8>> = (0..64u8)
        .map(|serial| {
            let name = format!("decoy {serial}");
            crate::x509_built::certificate(&[0x10, serial], &name, &name, &[])
        })
        .collect();
    let mut others: Vec<Certificate<'_>> = decoys.iter().map(|der| certificate(der)).collect();
    others.push(certificate(&mid));
    assert!(
        others.len() > MAX_CANDIDATES,
        "the decoys alone fill the bound"
    );
    let anchors = TrustAnchors::of(&[certificate(&root)]);
    let answer = validate(
        &certificate(&leaf),
        &others,
        &anchors,
        &Material::none(),
        WITHIN,
    );
    assert!(
        matches!(answer, Trust::Anchored { length: 2, .. }),
        "the intermediate is chosen by its name: {answer:?}"
    );
}

/// Sixty-five certificates that each could issue the target, one more than [`MAX_CANDIDATES`],
/// none of whose signatures verifies: the search that finds no path says that it was cut, and how
/// many the names asked for, rather than that there is no path (review 2499's G10, ADR 6054).
#[test]
fn a_search_cut_at_its_candidates_names_the_cut() {
    let target = crate::x509_built::certificate(&[0x01], "X", "target", &[]);
    let issuers: Vec<Vec<u8>> = (0..65u8)
        .map(|serial| crate::x509_built::certificate(&[0x10, serial], "Y", "X", &[]))
        .collect();
    let anchor = crate::x509_built::certificate(&[0x02], "Y", "Y", &[]);
    let others: Vec<Certificate<'_>> = issuers.iter().map(|der| certificate(der)).collect();
    let anchors = TrustAnchors::of(&[certificate(&anchor)]);
    let answer = validate(
        &certificate(&target),
        &others,
        &anchors,
        &Material::none(),
        WITHIN,
    );
    assert!(
        matches!(
            answer,
            Trust::Cut {
                bound: SearchBound::Candidates { named: 65 },
                ..
            }
        ),
        "the candidates' bound is named: {answer:?}"
    );
}

/// Sixty-four self-issued certificates under the anchor's name: every placement reaches the
/// anchor by name and no walk verifies, so the search runs out of [`MAX_STEPS`] and says so
/// rather than that there is no path (review 2499's G10, ADR 6054).
#[test]
fn a_search_stopped_at_its_steps_names_the_cut() {
    let target = crate::x509_built::certificate(&[0x01], "X", "target", &[]);
    let issuers: Vec<Vec<u8>> = (0..64u8)
        .map(|serial| crate::x509_built::certificate(&[0x10, serial], "X", "X", &[]))
        .collect();
    let anchor = crate::x509_built::certificate(&[0x02], "X", "X", &[]);
    let others: Vec<Certificate<'_>> = issuers.iter().map(|der| certificate(der)).collect();
    let anchors = TrustAnchors::of(&[certificate(&anchor)]);
    let answer = validate(
        &certificate(&target),
        &others,
        &anchors,
        &Material::none(),
        WITHIN,
    );
    assert!(
        matches!(
            answer,
            Trust::Cut {
                bound: SearchBound::Steps,
                ..
            }
        ),
        "the steps' bound is named: {answer:?}"
    );
}

/// **ETSI TS 119 172-4 V1.2.1 REQ-4.2-03 c) ii)'s freshness is the signing certificate's alone**
/// (review 2388 Y09, ADR 9040). A hierarchy of three — [`freshness::ROOT`], the authority
/// [`freshness::AUTHORITY`] it issued, and the signer [`freshness::SIGNER`] the authority issued —
/// with the signer's CRL issued after the instant asked about and the authority's CRL a month
/// before it, inside its own `thisUpdate` to `nextUpdate` window.
///
/// The bound stated for the target alone ([`super::PathInputs::target_revocation_issuance`]) asks
/// the signer's CRL to be fresh and judges the authority's by its window, so the path's status is
/// good. The calibration (trap 13) is the same bound stated for every certificate
/// ([`super::PathInputs::revocation_issuance`]), under which the authority's CRL is stale and
/// the status is not good.
#[test]
fn a_freshness_bound_for_the_signing_certificate_leaves_its_authoritys_crl_to_its_window() {
    use super::{EndEntityAnchors, PathInputs, Purpose, validate_constrained};
    use crate::revocation::Issuance;
    let (root, authority, signer) = (
        hex(freshness::ROOT),
        hex(freshness::AUTHORITY),
        hex(freshness::SIGNER),
    );
    let crls = [hex(freshness::ROOT_CRL), hex(freshness::AUTHORITY_CRL)];
    let crls: Vec<&[u8]> = crls.iter().map(Vec::as_slice).collect();
    let material = Material::read(&crls, &[]);
    assert!(material.refused.is_empty(), "{:?}", material.refused);
    let anchors = TrustAnchors::of(&[certificate(&root)]);
    let others = [certificate(&authority)];
    let target = certificate(&signer);
    let fresh = Issuance {
        fresh_after: Some(freshness::ASKED),
        ..Issuance::default()
    };
    let status = |inputs: &PathInputs| {
        let validation = validate_constrained(
            &target,
            &others,
            &anchors,
            &material,
            freshness::ASKED,
            Purpose::Unstated,
            inputs,
        );
        let Trust::Anchored {
            length, revocation, ..
        } = validation.trust
        else {
            panic!("the fixture chain validates: {:?}", validation.trust);
        };
        assert_eq!(length, 2, "the signer and its authority");
        revocation
    };
    let signer_only = status(&PathInputs {
        target_revocation_issuance: Some(fresh),
        end_entity_anchors: EndEntityAnchors::IssuersOnly,
        ..PathInputs::default()
    });
    assert!(
        matches!(signer_only, Revocation::Good { covered: 2, .. }),
        "{signer_only:?}"
    );
    let every_certificate = status(&PathInputs {
        revocation_issuance: fresh,
        ..PathInputs::default()
    });
    assert!(
        !matches!(every_certificate, Revocation::Good { .. }),
        "the calibration: the authority's CRL is not fresh: {every_certificate:?}"
    );
}

/// A hierarchy of three issued for [`a_freshness_bound_for_the_signing_certificate_leaves_its_authoritys_crl_to_its_window`]
/// with `openssl` 3.5 (RSA 2048, SHA-256, every certificate valid 2026-01-01 to 2036-01-01), on the
/// footing [`fixtures`] states: test vectors rather than oracles.
mod freshness {
    use crate::x509::Instant;

    /// 2026-12-01T00:00:00Z: after [`ROOT_CRL`] was issued and before [`AUTHORITY_CRL`] was.
    pub(super) const ASKED: Instant = Instant::from_unix_seconds(1_796_083_200);

    /// `C=AT, O=quorra, CN=quorra freshness test root`, self-signed, `cA` `TRUE`.
    pub(super) const ROOT: &str = "\
    308203563082023ea00302010202143f86f330f08d52c66f7d34620c22225e57b1c478300d06092a864886f70d01010b\
    05003043310b3009060355040613024154310f300d060355040a0c0671756f7272613123302106035504030c1a71756f\
    7272612066726573686e657373207465737420726f6f74301e170d3236303130313030303030305a170d333630313031\
    3030303030305a3043310b3009060355040613024154310f300d060355040a0c0671756f727261312330210603550403\
    0c1a71756f7272612066726573686e657373207465737420726f6f7430820122300d06092a864886f70d010101050003\
    82010f003082010a0282010100b4d6f28327d7e8d205df295380866bffc0b41729b10de0bbd24567c9fa9ab11f3290e0\
    0bc17bdc691673eae0cdbabbfe19170e5a387c0625cae19e50ba336c441cbfc6e3e1f52db84724b65680dbba02710493\
    f15eded8d09b44cf0fb4e7422844869f3118462c9836069a52d6db1a512eb4cfe476841d9ffba8dc6fd0a3052bc4fb56\
    8e2fc5360d88933fe6f351c3b3178a02371a0ab608071e8429648370f00ceda7028ea84244cc501d8a812b961c99323b\
    785bb5133eb6681c6f821808d9cc5e6f07a58de30841b140c3e0380a3c3b6032424069450da6ebf6421d6559165fcc2c\
    8c3a8a08e57be65acfb3189bc983ca336de9d582d36edc06143d1b6b230203010001a3423040300f0603551d130101ff\
    040530030101ff300e0603551d0f0101ff040403020106301d0603551d0e041604144a3d75bee1f0f0eefeb54bbc322d\
    e20d25855fd2300d06092a864886f70d01010b050003820101007c4d71ecfe943b6fdb18791aa7003acf7c30fc1e6cd4\
    392249991b4f9bdadc757b53ea9bc06d23be67a52f10bb4a2bbc1bfce361b4b0bb8a6cc463585c2c1156d5631c7309a2\
    9dafb766e28c38681305a1d053be5f68c6877924f22e03094b40e409d84397d2fc8894d45ba12212a4825a6acc5b3e1a\
    5c5ede9310fb26712cd7b40be150cb850154142df27acc675bd0dc8d2d4db0f3f52c6ca0a6a305ca9b91773285b24243\
    7cb5907752e22522d7ab994c97db1aaef69cef9944e4a3cfc2ac0210f8272986112a7c8f8df3a5244517bb3cb1afb01e\
    fbd3bdc4ae41f8c070ca24389b43f451caaf4c4c4cd2bcfa645e73d3605b39f51654ce63d389e3df2774";

    /// `CN=quorra freshness test authority`, issued by [`ROOT`], `cA` `TRUE`, `keyCertSign` and
    /// `cRLSign`.
    pub(super) const AUTHORITY: &str = "\
    3082036930820251a003020102020102300d06092a864886f70d01010b05003043310b3009060355040613024154310f\
    300d060355040a0c0671756f7272613123302106035504030c1a71756f7272612066726573686e657373207465737420\
    726f6f74301e170d3236303130313030303030305a170d3336303130313030303030305a3048310b3009060355040613\
    024154310f300d060355040a0c0671756f7272613128302606035504030c1f71756f7272612066726573686e65737320\
    7465737420617574686f7269747930820122300d06092a864886f70d01010105000382010f003082010a0282010100ae\
    fcf76d3172b4285c9b783b566185c4f8ead63271698f910f6d65d04a91beb54a60e531e74683847bea6b80935e348760\
    e505d646b4a975fc0a12238a9554c790abaee5bb8db8901df49315c696173222b4466502ebff1ab8829cbc15c616666c\
    0d70c21aa1a72c7b79836b19aadb7b02703edd2553474b95fe9165511230d5429e8d35a5851bd0c78a595dbfc24142c2\
    3a51adda41a99a903d3a568f78d0ab453994992c2ab8d140021ffe0419150b37daf629bb3ee36c6c0e10a0ccd57914f7\
    10c7e2d82102e9a05dfd9a6cf82e10886896bc62520de2aea05e351eb61653491b8db8517d6d76e8ba55f73129ef463e\
    d9bda22fc7ee0fc96ab98f55582f930203010001a3633061300f0603551d130101ff040530030101ff300e0603551d0f\
    0101ff040403020106301d0603551d0e04160414dfd229c9b4a5dc6c36b7f56f5e8c313315941b96301f0603551d2304\
    18301680144a3d75bee1f0f0eefeb54bbc322de20d25855fd2300d06092a864886f70d01010b05000382010100553f94\
    c05aac7baca0659fa1d3f2cbff91799732e28eda2d0e478e3c754214b5cc8b45af9e4fc6e256f6f11b9561005395b16e\
    5ab68a1b794e3d7fa550864701a6e806c400803681f1fdf9ab449e1a846275d4903c95a08666a2203329e7ba3adbafd8\
    1a015a33cf9c9737658beff554e74052e48d55191c3a751c633e5a2024c1c28e0261ea118a6f981410323ac93c87791c\
    469ec9b1711e9e8ecb910ca40b8bbdf3043adf4fdc04d92b2e9d67a1ce5bf3e4ccd605d4622844d794929caf003277b4\
    3f7553fc795557cc864aa76288790333e854975a0d6d17027be3a86e5e7db1bd6a5e20dd9885ff5a98f557f9214b55ee\
    4d8fd81a272386a16cfcf5b30b";

    /// `CN=quorra freshness test signer`, issued by [`AUTHORITY`], `cA` `FALSE`.
    pub(super) const SIGNER: &str = "\
    3082036830820250a003020102020103300d06092a864886f70d01010b05003048310b3009060355040613024154310f\
    300d060355040a0c0671756f7272613128302606035504030c1f71756f7272612066726573686e657373207465737420\
    617574686f72697479301e170d3236303130313030303030305a170d3336303130313030303030305a3045310b300906\
    0355040613024154310f300d060355040a0c0671756f7272613125302306035504030c1c71756f727261206672657368\
    6e6573732074657374207369676e657230820122300d06092a864886f70d01010105000382010f003082010a02820101\
    00bb82c1ac2e5b5fe1a3fe61f7957e9bbff8b1ad90953ee20cafb2ba4fc27d2d4c2984797f10a215a3156542b94939f3\
    b68006f44bab450c16b1926c06b20c0445682e02816479b7942c9399e9014a718935ff491033bbac56646fe4c49ae2dd\
    6b2fcc1caa127d27409ae59a225ff96de532de896f0274c9814f501dfe03b2b009c7270f97052d871c45f8fb3979bf49\
    4a8a44b78c0273bce8116cc5ec7bc7cc94f0a005474279c7b5d4c825b7d124e1203826ecaa03a7c23afb7139f24a5493\
    f20a12ab62ad4ed818ff5fcb0e9588d9521342b433fc8edb5ee0192cce4e24535509b37ab81072085940ed36c70909cd\
    625b9b2972a2522203adac865fc270e2d30203010001a360305e300c0603551d130101ff04023000300e0603551d0f01\
    01ff0404030206c0301d0603551d0e0416041439220a4b5b146b1b1fc8c907d4618d9dada5713f301f0603551d230418\
    30168014dfd229c9b4a5dc6c36b7f56f5e8c313315941b96300d06092a864886f70d01010b050003820101007473036b\
    a348c6824f89d4932a001781589dc8f54dfe4f1af373251f55510252de84578abeb51179c0fa8bba3f6390f2dca59895\
    15494f0a75e50a87053526132e54cfaa1e71784e115517bc7aa543838ef7806394ca135dc78cea90a1990981ecb2c262\
    e1c2411e2c124eb0397fe26760954acc8a8100efdbdb41c48a249ff0b81eb577c0807f830f348e9430783787fe61c65c\
    3636aeafee96fba800d2ea67a61c38bcf522e7195be65b2fdd9666baa18a33869e4d44a4767e85c90a5255545cdaabf5\
    58321f8188fe286335895a632dee7b5fa5541b40e96cc860b84d164339403049bcaa4c7437c4d3ff1e0a752bbd6c810b\
    1489297d9fba860099add7d2";

    /// [`ROOT`]'s CRL, `thisUpdate` 2026-11-01, `nextUpdate` 2036-11-01, listing nothing.
    pub(super) const ROOT_CRL: &str = "\
    3082019c308185020101300d06092a864886f70d01010b05003043310b3009060355040613024154310f300d06035504\
    0a0c0671756f7272613123302106035504030c1a71756f7272612066726573686e657373207465737420726f6f74170d\
    3236313130313030303030305a170d3336313130313030303030305aa00e300c300a0603551d140403020101300d0609\
    2a864886f70d01010b050003820101000812c938b531a7412e1c76bb8579d9051c839074ca0f1f1d879198c4f2b5f046\
    8f1aea83e3b5dd1fbf7021d06514bc86c1bda95914fb389d5974dd9bd840e797ed9529e5271bf1732875122966935e14\
    318770a5f8e61f15ffa72c29447dd6ed2a89d70dae86d1a3e0c2a846407c028240e536b45b47107f86237c8cec9e8e93\
    3593d57aad96703426c03f7251ef552b5117c3e4c17bf0153192568da81462b4a90cc20e77f189cd31c1836aaf3503c4\
    fa91c7814532a3020cc222e4252c57a7ff2560113a707208d56640587cc9b81b8720cd09c34ae00572e1a2815b8c327f\
    cd711c5e5cb99018275a85e139ca92b5321a7951cf874a3428ba9df74f8e88be";

    /// [`AUTHORITY`]'s CRL, `thisUpdate` 2026-12-02, `nextUpdate` 2036-12-02, listing nothing.
    pub(super) const AUTHORITY_CRL: &str = "\
    308201a130818a020101300d06092a864886f70d01010b05003048310b3009060355040613024154310f300d06035504\
    0a0c0671756f7272613128302606035504030c1f71756f7272612066726573686e657373207465737420617574686f72\
    697479170d3236313230323030303030305a170d3336313230323030303030305aa00e300c300a0603551d1404030201\
    01300d06092a864886f70d01010b05000382010100a1bccd3f302bc27880d998b222ce124b4651bf5029a05873278348\
    365cd86788a732af1ad1c8ffd28607994df8327e4cfdb5b61936bdc42152dd1b6f182f2b4dc936a0fd65367766968c5c\
    adaf6635d9b18ac6feeaf02abc2a6ff40ef84409c30f4e3b6a4edc8bbded1746868ab53b34adab9ddd94d180e6667f23\
    510c119106305b06742c2436b0117bda00bfc650f75a7e6aeef4772e92d1641b17577abb3922df1288c642a57903aba1\
    bc947cd7510e8031ad368c0fd275dd8e01ef3f023bcea3df5b58ddeb705455e909c593862332b761eb8c235755b41514\
    eea058a6904c657870cbd157f204a1d268222c0f3a972fa554626b44503b11011ecd0ad195";
}
