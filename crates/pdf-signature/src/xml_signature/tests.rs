//! XML Signature's core validation, one requirement at a time, over lists signed here.
//!
//! **Every expected value is derived by hand from the Recommendations, not computed by the code
//! under test.** Each fixture is written already in its exclusive canonical form (Exclusive XML
//! Canonicalization 1.0 section 3: the root declares the one prefix it uses, no element is empty
//! in the short form, attributes are in order), so the octets a reference digests are the
//! fixture's own text with the `ds:Signature` element cut out (XML Signature 1.1 section 6.6.4),
//! and `ds:SignedInfo`'s canonical form is its text with the `ds` declaration it inherits written
//! on it. The digest and the signature are computed over those literal strings; the
//! canonicaliser's output is never an input to an expected value.
//!
//! The two keys were made once with `openssl genrsa 2048` and `openssl req -x509` under the round's
//! scratch directory; the signature is RFC 8017 section 8.2.1's RSASSA-PKCS1-v1_5 computed here
//! (EMSA-PKCS1-v1_5 of section 9.2, then RSASP1 of section 5.2.1), so a positive verification
//! needs no other implementation's output.

use super::*;
use crate::trusted_list::tests::base64_of;
use crate::x509_fixtures::hex;
use pdf_pki::bigint::{Integer, Modulus, modpow};

/// The list-of-trusted-lists signer's modulus.
pub(crate) const LOTL_N: &str = "\
    95dc3d7013bcf8e347642300420c3bf176ebcf88da1c826d0e246287fb98f1c49bc8252456447e9fde770c573a7f\
    f626a9ccc0a0dbd8ccfa531c051f9df054ac04c34243c7137ffb9954c1d1fb5f1a8b64288fa9911c4a2426ab09b0\
    096e26168a0cebec1b91e0becbf11419d734987d38f5042bdd3338965a695d1cee13979718c48afbbd8d3159cdf7\
    3fbde09a75bc2cf9ea8d2eb6a81a51487e13a95f3659df8a22dddaf1545d9e5ca9fac3cd2213f418be748d58b3fb\
    394056cea9ffc42f87a9ddfd02eeac9b4eca946c33480e33d8e343c7ca7c1be659897a2103b0442f03c9925fdd55\
    83502e49432e177a5e6a46348a11600ae5cbd1c728d3cfaeb811\
";

/// Its private exponent.
pub(crate) const LOTL_D: &str = "\
    23f3c7c986480fc3219d79c82b6599513f4bd368ec40155f946fa633cebdcd42c8722676fbe5f2d03d2427bc7037\
    1816ae7b30bb66ad872a319b71f48e84d9cb6b03c277558b42be59a011350f2eac6f99d7cbf4ccf0bc836fc36e24\
    e2c8f4da48c450d53ec8008dc58a50b2e258fbe70ed863e7ccbee7bf2a719ca51423747a57f5c801ef0f9ab253a9\
    90162b593844a403d0acefbbdff08880f3f268990722a79e1cf8c6561e49094e409bcfd7e247cc6865648f39ba7a\
    76f3da723aee06ff665849d143129ba7971d82a92d6162b86352aa2d223b4df6a136d102059b35d3d4eb2e607f02\
    3a158fc33e775935503d5a6e9550447a1bd5986bc4d35a1f71\
";

/// Its self-signed certificate: `C=EU`, `O=European Commission`, key usage `digitalSignature`,
/// extended key usage `id-tsl-kp-tslSigning`, `cA` false (TS 119 612 clause 5.7.1).
pub(crate) const LOTL_CERT: &str = "\
    3082035930820241a003020102020101300d06092a864886f70d01010b05003046310b3009060355040613024555\
    311c301a060355040a0c134575726f7065616e20436f6d6d697373696f6e3119301706035504030c105465737420\
    4c4f544c207369676e6572301e170d3236313131323134333732345a170d3436313130373134333732345a304631\
    0b3009060355040613024555311c301a060355040a0c134575726f7065616e20436f6d6d697373696f6e31193017\
    06035504030c1054657374204c4f544c207369676e657230820122300d06092a864886f70d01010105000382010f\
    003082010a028201010095dc3d7013bcf8e347642300420c3bf176ebcf88da1c826d0e246287fb98f1c49bc82524\
    56447e9fde770c573a7ff626a9ccc0a0dbd8ccfa531c051f9df054ac04c34243c7137ffb9954c1d1fb5f1a8b6428\
    8fa9911c4a2426ab09b0096e26168a0cebec1b91e0becbf11419d734987d38f5042bdd3338965a695d1cee139797\
    18c48afbbd8d3159cdf73fbde09a75bc2cf9ea8d2eb6a81a51487e13a95f3659df8a22dddaf1545d9e5ca9fac3cd\
    2213f418be748d58b3fb394056cea9ffc42f87a9ddfd02eeac9b4eca946c33480e33d8e343c7ca7c1be659897a21\
    03b0442f03c9925fdd5583502e49432e177a5e6a46348a11600ae5cbd1c728d3cfaeb8110203010001a352305030\
    0e0603551d0f0101ff04040302078030110603551d25040a30080606040091370300301d0603551d0e0416041409\
    766e79ca200aa394685f5a713e2eaf3b60ce2f300c0603551d130101ff04023000300d06092a864886f70d01010b\
    05000382010100370e6db563eb0d4fc24ebb53fa60cf413eba703671eca4bfc74e1912a01559f319c19f48c8e38c\
    2cd3ea5e28520bfaea4ac9d3e90100b6bcc625fb6ef88214f9d26d5d50021e80067b1027f60580e35006fc6b3b2c\
    2795f6e35b06347df44770533d4b6eacb1a58c59d6adc5f5e8164d052a6900c03189d4d97be6406efc67ed859dc1\
    2bcaa81c7e259f8fdd52ca2caa095cf53b00fc1f0bf2fa18244024b1a656b4a96cbd6600caacf87b1900a4fcb511\
    4f5660824e9139146f6a4f74dc1c76546466ea827e4a98104e9ac3f6936adaf0de49ac3bc72759871534068561cc\
    7f235aa12ed61e96e060c2b4ce257d615cb5857b373c324a9ed29abf207c792a93\
";

/// A Member State scheme operator's modulus.
pub(crate) const MEMBER_N: &str = "\
    c9fd122bb6f9be5e7fce4d3939e736dfdd2b82cc32f7b76e72d501ed44030bd383955f925a2ded47af55c6165db8\
    13e44db69ca8f5722218c68eb6e92e91928cb43caec5ac54da812ffd1c510424079ed034830af0289a108f6890c6\
    79b3aa14f43b6af6b33942e25ae55d9ab3c8f6bf2a112cb0c0dc87ed15319a27012fecb93b2ab1614941b4c68df1\
    4b841f320cb90c886ffd71644116d1e11c38a250839b3e33aa85493e5f84eb834c14fb3ec562a111aa8eb4de6841\
    4a63aacba5294b6f6d27396407b63aecfc22b4d95f5dbc8563f4aab9554ee5901423d72c36252a4de9a39e38e5a2\
    6cd8db9d28232920c70e2d9b5198f5bbcd28295ad210769ebfdd\
";

/// Its private exponent.
pub(crate) const MEMBER_D: &str = "\
    03b897cc6fb32b75f8e0c7676b2653f5227bef62ecfac749a4efeba32aacebb0da81b6a059979dac1912241e115d\
    421b389b4948e0e20362cacaf79a55734a6c867d7fb2c08ea79fd84f24bb115a75e6cfc0729191af0dccdef776d8\
    a686a576d15baedd709bce1c4c1461a4674a27d189bd85ec93aba70d65108eddc7c07c44923d77721b9e99289bd3\
    21be8c10400f640b1d51abf64cdec8866f2f82daba2349944a21588bfd0984ebfc9dd811276df0a9d067edd63adc\
    aa288423e7dca768c669ec226a8a91384c99ed2028f361826a07bdda99aaae066cfe15a0f4ec8559508d0c44b7b5\
    5ee8bb46543a73da338c8b24db5ca9e25cbf7547377a354b8e79\
";

/// Its self-signed certificate: `C=AT`, `O=Test Scheme Operator`, the same extensions.
pub(crate) const MEMBER_CERT: &str = "\
    308203573082023fa003020102020102300d06092a864886f70d01010b05003045310b3009060355040613024154\
    311d301b060355040a0c145465737420536368656d65204f70657261746f723117301506035504030c0e54657374\
    204154207369676e6572301e170d3236313131323134333732345a170d3436313130373134333732345a3045310b\
    3009060355040613024154311d301b060355040a0c145465737420536368656d65204f70657261746f7231173015\
    06035504030c0e54657374204154207369676e657230820122300d06092a864886f70d01010105000382010f0030\
    82010a0282010100c9fd122bb6f9be5e7fce4d3939e736dfdd2b82cc32f7b76e72d501ed44030bd383955f925a2d\
    ed47af55c6165db813e44db69ca8f5722218c68eb6e92e91928cb43caec5ac54da812ffd1c510424079ed034830a\
    f0289a108f6890c679b3aa14f43b6af6b33942e25ae55d9ab3c8f6bf2a112cb0c0dc87ed15319a27012fecb93b2a\
    b1614941b4c68df14b841f320cb90c886ffd71644116d1e11c38a250839b3e33aa85493e5f84eb834c14fb3ec562\
    a111aa8eb4de68414a63aacba5294b6f6d27396407b63aecfc22b4d95f5dbc8563f4aab9554ee5901423d72c3625\
    2a4de9a39e38e5a26cd8db9d28232920c70e2d9b5198f5bbcd28295ad210769ebfdd0203010001a3523050300e06\
    03551d0f0101ff04040302078030110603551d25040a30080606040091370300301d0603551d0e041604143056a6\
    1cf98268ebaba1c276b69bfa4659d7751c300c0603551d130101ff04023000300d06092a864886f70d01010b0500\
    0382010100329da96c76bd7aba2a04f70af7c351faa04aeff5298a2ce16df0cd114d04f967d26e35da85e47f4996\
    5577bb1d35924291f5ca404062f6ecdb03aba4b61b8aaebc16c8797fbde2d6d23c8fa74576bb0cf150128c36615b\
    1ccab6ff05d8913ffdfd40ef1892f4105c79dd6dcc211be6de7b04644010cd93c3b34eed2a6f5c2bc619b7910b4d\
    9f0cfa3fc025f9b6b3edff574107d90c51c3914a994c47799cbf06be5ee2a2b64eec80e65b7aab29190480e703e9\
    4cf1a8507124cddfa1dab070f376907a11a444f0b1d02f8f2ad2f9a469df785bfa31cbe295c0ae7961ed11c6b885\
    4e7f9f809be175f4391aef48cc9bdf0baa63b668a915c9c629aeb2f924aa92\
";

/// The modulus of an `id-RSASSA-PSS` key stating no parameters, as Germany's list signer's is.
pub(crate) const PSS_OPEN_N: &str = "\
    a4080b1e2726c163b540343dbe24ed0bd3ea5fbd2332b7dfc0ee53d8060b8d705c7369a26c4d5ef0282263a81a93\
    09a877b35232c270ec299321d5d5ad1afd3f34e757ee4fdec9a2a661a2031cc40818d028222f1231f5e88b624d33\
    877f0f626de084af49a5fe1508c713c188e0a23581a7f33c2ed4455df1c1953901e6cf7c06dbda6dbe07b87468e7\
    90287e814b88c31b1bb8ad12fe4a65bbe149bcc3680b121d0161e6591f1f2903f1ae7dc7aeb09da0b33d47218a1d\
    c78c4700536d4f4934646c76546063c03bf25b45fbb03f10d0e4f6ab540afb6c25fd4d9bf408d81aa4e9fb9fee7b\
    5874abfa8080b1ed71c51abbaf8e11a5ed988616a7f497e08be7\
";

/// Its private exponent.
pub(crate) const PSS_OPEN_D: &str = "\
    3d048cf63384342e5e0f3b1fb8aacdcf378e98fca7aa474221e7c622b6e4f74153f2ced9cfc5dc4a23f3def47aa6\
    35d2886c99682e72893751f7252f6e4c7ae6574cb3a5ffea1541bef8d4a6a9bdb6715c858169d72fe49513bc8691\
    6396fd67150e8eed11cd80bddc5d09d9558c926aab0789f0da4eb65b23026afb20dcf653494d9789871fc7afa332\
    2f713c87318b36f92dc09827aa7fb4b24ae0cecdcbfcdff9c12059b7c1266107a3f6ed7d48334e58cc45ac5326c9\
    e88027f626396a35d1ee68ff588b5b0aa785b413ebbf42c61bee682228a8247b7e63a806646adc237fdbc2864fc0\
    2b78f61435fe801f4b46caeaf73aa728edb5b50cf2025b352c49\
";

/// Its self-signed certificate, `openssl req -x509` over the key.
pub(crate) const PSS_OPEN_CERT: &str = "\
    308203ca3082027ea003020102020107304106092a864886f70d01010a3034a00f300d0609608648016503040201\
    0500a11c301a06092a864886f70d010108300d06096086480165030402010500a203020120304b310b3009060355\
    040613024445311d301b060355040a0c145465737420536368656d65204f70657261746f72311d301b0603550403\
    0c14505353206c697374207369676e6572206f70656e301e170d3236313131333034313033315a170d3336313131\
    303034313033315a304b310b3009060355040613024445311d301b060355040a0c145465737420536368656d6520\
    4f70657261746f72311d301b06035504030c14505353206c697374207369676e6572206f70656e30820120300b06\
    092a864886f70d01010a0382010f003082010a0282010100a4080b1e2726c163b540343dbe24ed0bd3ea5fbd2332\
    b7dfc0ee53d8060b8d705c7369a26c4d5ef0282263a81a9309a877b35232c270ec299321d5d5ad1afd3f34e757ee\
    4fdec9a2a661a2031cc40818d028222f1231f5e88b624d33877f0f626de084af49a5fe1508c713c188e0a23581a7\
    f33c2ed4455df1c1953901e6cf7c06dbda6dbe07b87468e790287e814b88c31b1bb8ad12fe4a65bbe149bcc3680b\
    121d0161e6591f1f2903f1ae7dc7aeb09da0b33d47218a1dc78c4700536d4f4934646c76546063c03bf25b45fbb0\
    3f10d0e4f6ab540afb6c25fd4d9bf408d81aa4e9fb9fee7b5874abfa8080b1ed71c51abbaf8e11a5ed988616a7f4\
    97e08be70203010001a3533051301d0603551d0e0416041491778d277719c3be3e0205133637203c96a0d1c2301f\
    0603551d2304183016801491778d277719c3be3e0205133637203c96a0d1c2300f0603551d130101ff0405300301\
    01ff304106092a864886f70d01010a3034a00f300d06096086480165030402010500a11c301a06092a864886f70d\
    010108300d06096086480165030402010500a2030201200382010100794e431df502fbaed48018c93e7f4a8a9abd\
    dfed6d480ce932319d1f70e2c2101c29f56774fb43331c96949d9c7e5febca21c68b18afa41f1993583f79439a44\
    18a8e1db4b8b2272b5fa6dc27f323e43dd4b29c465c38c9806d1c76c06ac8e9f73f1ac688ee5e4c66e4a87aa102a\
    a559dce6a453c2f10b8e83d5bce0a6e9a1b1c9866ff59ce4a18394ff6b601054689f74b0f477fa1ee82f197aea85\
    1d91dce69bf043edbc4beb767aa86622750d289b6e93fe193c674147718b5ccba816b4e1e423b44707c4d9a8aec7\
    6c8b32d4da902d22d802142768a9509b33dcb1d87a761b1a00d5446a671e584483b0d8534d6bffba6299d80f2824\
    afadfb4709deb84a\
";

/// The modulus of an `id-RSASSA-PSS` key restricted to SHA-256, MGF1 over SHA-256, 32-octet salt.
pub(crate) const PSS_BOUND_N: &str = "\
    a49d6c341ae520612c88f105b87564a3e018b1589974604fc6ea70a26299d5c31556da7749733f5d495516356df8\
    b9e1aa3769d4a8263cccc19364be283750f5bfd3f44644283fc7c3d0a6db9dc17df38c8a141d6f921b965d646a75\
    688bfdbe90ac17481413b890fc79c8076e14f22dc599d75a32979c86340eeca4daa9ca08beac34f373f896491904\
    51d634560247e445430338d116761b8e6501e1ac6b7d98c7b9a23a65480df3820f4ccbd65af7649265481b5ed0f6\
    f2d3bba97be3217fe89299c315c348958565faffec279e7f882c0d52764754823364982ce8cc94b84b8ed760744e\
    bb5302ca8856daa30d902e3b7d674857cb406a13a26b5c7e3a55\
";

/// Its private exponent.
pub(crate) const PSS_BOUND_D: &str = "\
    056f7d472b2c2da987c2edd27688c9cdef746146bfaa6c13b649bf765d331f2fd5e08c4e2c0ab628ea66f8d8c2cc\
    d7b66fdc6c8e2d0f362abca995460225f1726be71fc5c2326208c29a7d27fb498c53226cdcc52c0df303400a34c9\
    b3ae0baee3300b84c1c4f4ef34a700c7de06ab087fe1d88e8de51bb202be0b6a561e0d21b73ac7b7a1c4b3d8120b\
    79e90d7f5d97123dbb62708fac27f97168855113bd7a7e19eed03d64dfe05a596bf54af229cb15df1b4950547b04\
    80e10aac421b163b9db58226c6abba403b64b612bd3e525fda7df9d3b9b78200acfaa96dca4b3790ab7c4c7e6c03\
    5267f810484e593c3d90755fd6fc043d0b1d9719624432d0d871\
";

/// Its self-signed certificate, `openssl req -x509` over the key.
pub(crate) const PSS_BOUND_CERT: &str = "\
    30820402308202b6a003020102020107304106092a864886f70d01010a3034a00f300d0609608648016503040201\
    0500a11c301a06092a864886f70d010108300d06096086480165030402010500a203020120304c310b3009060355\
    040613024445311d301b060355040a0c145465737420536368656d65204f70657261746f72311e301c0603550403\
    0c15505353206c697374207369676e657220626f756e64301e170d3236313131333034313033315a170d33363131\
    31303034313033315a304c310b3009060355040613024445311d301b060355040a0c145465737420536368656d65\
    204f70657261746f72311e301c06035504030c15505353206c697374207369676e657220626f756e643082015630\
    4106092a864886f70d01010a3034a00f300d06096086480165030402010500a11c301a06092a864886f70d010108\
    300d06096086480165030402010500a2030201200382010f003082010a0282010100a49d6c341ae520612c88f105\
    b87564a3e018b1589974604fc6ea70a26299d5c31556da7749733f5d495516356df8b9e1aa3769d4a8263cccc193\
    64be283750f5bfd3f44644283fc7c3d0a6db9dc17df38c8a141d6f921b965d646a75688bfdbe90ac17481413b890\
    fc79c8076e14f22dc599d75a32979c86340eeca4daa9ca08beac34f373f89649190451d634560247e445430338d1\
    16761b8e6501e1ac6b7d98c7b9a23a65480df3820f4ccbd65af7649265481b5ed0f6f2d3bba97be3217fe89299c3\
    15c348958565faffec279e7f882c0d52764754823364982ce8cc94b84b8ed760744ebb5302ca8856daa30d902e3b\
    7d674857cb406a13a26b5c7e3a550203010001a3533051301d0603551d0e0416041494e5e37af85fc981e6305c92\
    fe19020cd3b56c98301f0603551d2304183016801494e5e37af85fc981e6305c92fe19020cd3b56c98300f060355\
    1d130101ff040530030101ff304106092a864886f70d01010a3034a00f300d06096086480165030402010500a11c\
    301a06092a864886f70d010108300d06096086480165030402010500a20302012003820101006498e353cdf9ece2\
    1a537ec833ea86e20e85651a16933705300e226fd69a496cd503fa8bf93c1552f3a8c78e4ad4eac0a1663b715275\
    1231817a81473c29ccaaad0ed3881403cd7273293d72d5eddbdbef0e6ec34ddd97af822f68a7077d5825060d81c3\
    d2ae9b611a6bdb1259484af6095cb752674b7e8f5316c9b510b2b6414a02ca3e26860ef2838bc2051f4a222c2fe4\
    d056e888eac3e11b24cbe796db4ebd49cb62eeac88863e1269bb04171388e9dc6712390d7bccafd78c6ef0584c01\
    c06607369cac85aabf99b6b31a8a8164c1631349d99a8d0824d2d78dc68bc68e8442d9f5de38b18eefd07b289ffc\
    d65c710c34877f8ebb774576a6d33357bae1\
";

/// One of the two test keys.
#[derive(Clone, Copy)]
pub(crate) struct Key {
    n: &'static str,
    d: &'static str,
    certificate: &'static str,
}

/// The list-of-trusted-lists signer.
pub(crate) const LOTL_KEY: Key = Key {
    n: LOTL_N,
    d: LOTL_D,
    certificate: LOTL_CERT,
};

/// The Member State's scheme operator.
pub(crate) const MEMBER_KEY: Key = Key {
    n: MEMBER_N,
    d: MEMBER_D,
    certificate: MEMBER_CERT,
};

/// A list signer whose key is `id-RSASSA-PSS` with no parameters (RFC 4055 section 3.3's case 2).
pub(crate) const PSS_OPEN_KEY: Key = Key {
    n: PSS_OPEN_N,
    d: PSS_OPEN_D,
    certificate: PSS_OPEN_CERT,
};

/// A list signer whose key is restricted to SHA-256 parameters (section 3.3's case 3).
pub(crate) const PSS_BOUND_KEY: Key = Key {
    n: PSS_BOUND_N,
    d: PSS_BOUND_D,
    certificate: PSS_BOUND_CERT,
};

impl Key {
    pub(crate) fn certificate(self) -> Vec<u8> {
        hex(self.certificate)
    }

    /// RFC 8017 section 8.2.1 with SHA-256: `EM = 0x00 01 FF..FF 00 || DigestInfo || H`
    /// (section 9.2, the `DigestInfo` prefix of its note 1), then `s = m^d mod n`.
    pub(crate) fn sign(self, message: &[u8]) -> Vec<u8> {
        const SHA256_PREFIX: &str = "3031300d060960864801650304020105000420";
        let k: usize = 256;
        let mut tail = hex(SHA256_PREFIX);
        tail.extend(Digest::Sha256.compute(&[message]));
        let mut encoded = vec![0x00, 0x01];
        encoded.resize(k.saturating_sub(tail.len()).saturating_sub(1), 0xff);
        encoded.push(0x00);
        encoded.extend(tail);
        let modulus = Modulus::new(&Integer::from_be_bytes(&hex(self.n)).expect("n")).expect("n");
        let m = Integer::from_be_bytes(&encoded).expect("EM");
        let d = Integer::from_be_bytes(&hex(self.d)).expect("d");
        modpow(&m, &d, &modulus).be_bytes(k)
    }

    /// RFC 8017 section 8.1.1 with `hash` for both the message and MGF1 and a salt as long as the
    /// hash, which is what RFC 6931 section 2.3.10's `*-rsa-MGF1` methods fix: `EM` by section
    /// 9.1.1's EMSA-PSS-ENCODE at `emBits = modBits - 1 = 2047`, then `s = m^d mod n`.
    pub(crate) fn sign_pss(self, message: &[u8], hash: Digest) -> Vec<u8> {
        let k: usize = 256;
        let digest = hash.compute(&[message]);
        let salt = vec![0x5A; digest.len()];
        let encoded = pss::tests::emsa_pss_encode(hash, &digest, &salt, 2047);
        let modulus = Modulus::new(&Integer::from_be_bytes(&hex(self.n)).expect("n")).expect("n");
        let m = Integer::from_be_bytes(&encoded).expect("EM");
        let d = Integer::from_be_bytes(&hex(self.d)).expect("d");
        modpow(&m, &d, &modulus).be_bytes(k)
    }
}

/// The root's start tag, in canonical form: its one namespace declaration, then its `Id`.
pub(crate) const ROOT: &str =
    "<tsl:TrustServiceStatusList xmlns:tsl=\"http://uri.etsi.org/02231/v2#\" Id=\"TSL\">";

/// How a fixture's signature is shaped; [`Shape::ANNEX_B`] is TS 119 612 Annex B.1.0's.
#[derive(Clone, Copy)]
pub(crate) struct Shape<'a> {
    pub(crate) uri: &'a str,
    pub(crate) transforms: &'a [&'a str],
    pub(crate) canonicalization: &'a str,
    pub(crate) certificates: usize,
    /// `None` for `rsa-sha256`'s PKCS #1 v1.5, or the hash of RFC 6931's `*-rsa-MGF1` method.
    pub(crate) pss: Option<Digest>,
}

impl Shape<'static> {
    pub(crate) const ANNEX_B: Self = Self {
        uri: "",
        transforms: &[ENVELOPED_SIGNATURE, EXC_C14N],
        canonicalization: EXC_C14N,
        certificates: 1,
        pss: None,
    };
}

/// A list whose content after the root's start tag is `body` (written canonically), signed by
/// `key` in `shape`, the signature last among the root's children.
pub(crate) fn signed_with(body: &str, key: Key, shape: Shape<'_>) -> String {
    let close = "</tsl:TrustServiceStatusList>";
    // Section 6.6.4 removes the signature; section 4.4.3.3 the comments, of which there are none.
    let covered = format!("{ROOT}{body}{close}");
    let digest = base64_of(&Digest::Sha256.compute(&[covered.as_bytes()]));
    let transforms = shape
        .transforms
        .iter()
        .map(|uri| format!("<ds:Transform Algorithm=\"{uri}\"></ds:Transform>"))
        .collect::<Vec<_>>()
        .concat();
    let method = match shape.pss {
        None => "http://www.w3.org/2001/04/xmldsig-more#rsa-sha256",
        Some(Digest::Sha512) => "http://www.w3.org/2007/05/xmldsig-more#sha512-rsa-MGF1",
        Some(_) => "http://www.w3.org/2007/05/xmldsig-more#sha256-rsa-MGF1",
    };
    let inner = format!(
        "<ds:CanonicalizationMethod Algorithm=\"{}\"></ds:CanonicalizationMethod>\
         <ds:SignatureMethod Algorithm=\"{method}\"></ds:SignatureMethod>\
         <ds:Reference URI=\"{}\"><ds:Transforms>{transforms}</ds:Transforms>\
         <ds:DigestMethod Algorithm=\"http://www.w3.org/2001/04/xmlenc#sha256\"></ds:DigestMethod>\
         <ds:DigestValue>{digest}</ds:DigestValue></ds:Reference>",
        shape.canonicalization, shape.uri
    );
    // Exclusive canonicalisation renders on the apex the `ds` prefix it visibly utilizes.
    let canonical_info = format!("<ds:SignedInfo xmlns:ds=\"{DSIG}\">{inner}</ds:SignedInfo>");
    let value = base64_of(&match shape.pss {
        None => key.sign(canonical_info.as_bytes()),
        Some(hash) => key.sign_pss(canonical_info.as_bytes(), hash),
    });
    let certificate = format!(
        "<ds:X509Certificate>{}</ds:X509Certificate>",
        base64_of(&key.certificate())
    );
    let certificates = certificate.repeat(shape.certificates);
    format!(
        "{ROOT}{body}<ds:Signature xmlns:ds=\"{DSIG}\"><ds:SignedInfo>{inner}</ds:SignedInfo>\
         <ds:SignatureValue>{value}</ds:SignatureValue><ds:KeyInfo><ds:X509Data>{certificates}\
         </ds:X509Data></ds:KeyInfo></ds:Signature>{close}"
    )
}

/// A list signed in Annex B.1.0's shape.
pub(crate) fn signed(body: &str, key: Key) -> String {
    signed_with(body, key, Shape::ANNEX_B)
}

/// A body that is not a whole list: what this module verifies is the signature, not clause 5.
const BODY: &str = "<tsl:SchemeInformation><tsl:SchemeTerritory>AT</tsl:SchemeTerritory>\
                    </tsl:SchemeInformation>";

fn verify(list: &str) -> Result<Verified, XmlSignatureError> {
    verify_enveloped(list.as_bytes(), 4096)
}

/// Section 3.2: the reference's digest over the list without its signature, and the signature
/// over the canonical `ds:SignedInfo`, both hold, and the signer is the `ds:KeyInfo` certificate.
#[test]
fn a_list_signed_as_annex_b_requires_verifies_under_its_keyinfo_certificate() {
    assert_eq!(
        verify(&signed(BODY, MEMBER_KEY)),
        Ok(Verified {
            signer: MEMBER_KEY.certificate()
        })
    );
}

/// The plant: one character of the list changed after signing, and section 3.2.1's digest fails.
#[test]
fn a_list_changed_after_signing_fails_its_reference_digest() {
    let list = signed(BODY, MEMBER_KEY).replace(">AT<", ">DE<");
    assert_eq!(
        verify(&list),
        Err(XmlSignatureError::DigestDiffers(String::new()))
    );
}

/// Section 3.2.2: a signature value made by another key does not verify under the certificate.
#[test]
fn a_signature_by_another_key_fails_under_the_keyinfo_certificate() {
    let theirs = signed(BODY, LOTL_KEY);
    let value_of = |list: &str| {
        let start = list.find("<ds:SignatureValue>").expect("a value");
        let end = list.find("</ds:SignatureValue>").expect("a value");
        list.get(start..end).expect("a value").to_owned()
    };
    let ours = signed(BODY, MEMBER_KEY);
    let forged = ours.replace(&value_of(&ours), &value_of(&theirs));
    assert_eq!(verify(&forged), Err(XmlSignatureError::SignatureDiffers));
}

/// The same signature verifies with the root named by its identifier (section 4.4.3.3's bare
/// name), and both forms satisfy Annex B.1.0 rule 2.
#[test]
fn the_root_named_by_its_identifier_is_the_list_too() {
    let shape = Shape {
        uri: "#TSL",
        ..Shape::ANNEX_B
    };
    assert!(verify(&signed_with(BODY, MEMBER_KEY, shape)).is_ok());
}

/// Annex B.1.0 rule 3: `ds:SignedInfo` canonicalised by inclusive Canonical XML is refused by
/// name, whatever the arithmetic would say.
#[test]
fn a_signed_info_under_another_canonicalisation_is_refused_by_name() {
    let shape = Shape {
        canonicalization: canonical_xml::C14N,
        ..Shape::ANNEX_B
    };
    assert_eq!(
        verify(&signed_with(BODY, MEMBER_KEY, shape)),
        Err(XmlSignatureError::Canonicalization(
            canonical_xml::C14N.to_owned()
        ))
    );
}

/// Annex B.1.0 rule 2: a reference that digests the list without the enveloped signature
/// transform does not cover it. The transform's absence means the signature is digested too, so
/// the digest computed over the list without it differs first — which is the section 3.2.1 failure
/// a list signed this way would meet.
#[test]
fn a_reference_without_the_enveloped_transform_does_not_cover_the_list() {
    let shape = Shape {
        transforms: &[EXC_C14N],
        ..Shape::ANNEX_B
    };
    assert_eq!(
        verify(&signed_with(BODY, MEMBER_KEY, shape)),
        Err(XmlSignatureError::DigestDiffers(String::new()))
    );
}

/// A list whose one valid reference is repeated `copies` times over in its `ds:SignedInfo`. The
/// signature value is the original's, so it no longer verifies; what differs is whether the
/// references are digested first.
fn with_references(copies: usize) -> String {
    let list = signed(BODY, MEMBER_KEY);
    let start = list.find("<ds:Reference ").expect("a reference");
    let close = "</ds:Reference>";
    let end = list
        .find(close)
        .and_then(|at| at.checked_add(close.len()))
        .expect("a reference");
    let reference = list.get(start..end).expect("a reference");
    list.replacen(reference, &reference.repeat(copies), 1)
}

/// [`MAX_REFERENCES`]: at the bound every reference is digested — each is valid, so the
/// validation reaches section 3.2.2 and fails only there, on the stale value — and past it the
/// count is refused by name before any is canonicalised, so 5 000 copies cost no pass over the
/// list.
#[test]
fn references_past_the_bound_are_refused_before_any_is_digested() {
    assert_eq!(
        verify(&with_references(MAX_REFERENCES)),
        Err(XmlSignatureError::SignatureDiffers)
    );
    assert_eq!(
        verify(&with_references(MAX_REFERENCES + 1)),
        Err(XmlSignatureError::TooManyReferences(MAX_REFERENCES + 1))
    );
    let many = with_references(5_000);
    assert_eq!(
        verify_enveloped(many.as_bytes(), 1 << 20),
        Err(XmlSignatureError::TooManyReferences(5_000))
    );
}

/// TS 119 612 clause 5.7.1: `ds:KeyInfo` carries the operator's certificate and no other.
#[test]
fn two_certificates_in_keyinfo_are_refused() {
    let shape = Shape {
        certificates: 2,
        ..Shape::ANNEX_B
    };
    assert_eq!(
        verify(&signed_with(BODY, MEMBER_KEY, shape)),
        Err(XmlSignatureError::Certificates(2))
    );
}

/// A second `ds:Signature` beside the root's children, or a second element with the identifier a
/// reference names, is a wrapping shape and is refused rather than resolved.
#[test]
fn a_second_signature_or_a_second_identifier_is_refused() {
    let list = signed(BODY, MEMBER_KEY);
    let start = list.find("<ds:Signature ").expect("a signature");
    let end = list.find("</ds:Signature>").expect("a signature") + "</ds:Signature>".len();
    let signature = list.get(start..end).expect("a signature");
    let doubled = list.replace(signature, &signature.repeat(2));
    assert_eq!(
        verify(&doubled),
        Err(XmlSignatureError::Ambiguous("ds:Signature".to_owned()))
    );
    let shape = Shape {
        uri: "#TSL",
        ..Shape::ANNEX_B
    };
    let wrapped = signed_with(
        "<tsl:SchemeInformation Id=\"TSL\"></tsl:SchemeInformation>",
        MEMBER_KEY,
        shape,
    );
    assert!(matches!(
        verify(&wrapped),
        Err(XmlSignatureError::Ambiguous(_))
    ));
}

/// An unsigned list, a transform outside the four this crate computes, and a reference outside
/// the document are each named.
#[test]
fn what_is_not_computed_is_named() {
    let unsigned = format!("{ROOT}{BODY}</tsl:TrustServiceStatusList>");
    assert_eq!(verify(&unsigned), Err(XmlSignatureError::Unsigned));
    let xpath = "http://www.w3.org/TR/1999/REC-xpath-19991116";
    let shape = Shape {
        transforms: &[ENVELOPED_SIGNATURE, xpath],
        ..Shape::ANNEX_B
    };
    assert_eq!(
        verify(&signed_with(BODY, MEMBER_KEY, shape)),
        Err(XmlSignatureError::Unsupported(format!(
            "the transform {xpath}"
        )))
    );
    let shape = Shape {
        uri: "https://example.org/list.xml",
        ..Shape::ANNEX_B
    };
    assert!(matches!(
        verify(&signed_with(BODY, MEMBER_KEY, shape)),
        Err(XmlSignatureError::Unsupported(_))
    ));
}

/// Section 6.4.3's value is `r || s` at the order's width; the ECDSA fixture's DER value,
/// re-encoded that way, verifies under the same key, and the DER form itself does not.
#[test]
fn an_ecdsa_value_is_the_concatenation_of_r_and_s() {
    use crate::ecdsa::fixtures::{MESSAGE, P256_CERTIFICATE, P256_SIGNATURE, hex};
    let certificate_der = hex(P256_CERTIFICATE);
    let certificate = x509::parse(&certificate_der).expect("a certificate");
    let PublicKey::Ec(key) = certificate.public_key else {
        panic!("an EC key");
    };
    let der = hex(P256_SIGNATURE);
    // X.690: SEQUENCE, short length, then two INTEGERs, each its tag, short length and contents,
    // a leading zero octet where the top bit would otherwise read as a sign.
    let mut at = 2;
    let mut halves = Vec::new();
    for _ in 0..2 {
        let length = usize::from(der[at + 1]);
        let contents = &der[at + 2..at + 2 + length];
        let significant: Vec<u8> = contents.iter().copied().skip_while(|&o| o == 0).collect();
        let mut half = vec![0_u8; 32 - significant.len()];
        half.extend(significant);
        halves.extend(half);
        at += 2 + length;
    }
    let digest = Digest::Sha256.compute(&[MESSAGE]);
    assert_eq!(ecdsa::verify_concatenated(key, &halves, &digest), Ok(true));
    let mut plant = halves.clone();
    plant[40] ^= 1;
    assert_eq!(ecdsa::verify_concatenated(key, &plant, &digest), Ok(false));
    assert!(ecdsa::verify_concatenated(key, &der, &digest).is_err());
}

/// RFC 4055 section 1.2: a certificate whose key is `id-RSASSA-PSS` carries an RSA key "the
/// certificate user MUST only use ... for RSASSA-PSS operations". A list signed with RFC 6931
/// section 2.3.10's `sha256-rsa-MGF1` under such a key with no parameters (section 3.3's second
/// case, the shape of Germany's list signer) verifies, and a valid PKCS #1 v1.5 signature made with
/// the same private key is refused, because the key's owner excluded that scheme.
#[test]
fn a_key_restricted_to_pss_verifies_pss_and_nothing_else() {
    let pss = Shape {
        pss: Some(Digest::Sha256),
        ..Shape::ANNEX_B
    };
    assert_eq!(
        verify(&signed_with(BODY, PSS_OPEN_KEY, pss)),
        Ok(Verified {
            signer: PSS_OPEN_KEY.certificate()
        })
    );
    // The same key with RSASSA-PKCS1-v1_5: the arithmetic would pass, the restriction does not.
    assert!(matches!(
        verify(&signed(BODY, PSS_OPEN_KEY)),
        Err(XmlSignatureError::Unsupported(_))
    ));
    // A PSS value over other octets is still the arithmetic saying no.
    let mut changed = signed_with(BODY, PSS_OPEN_KEY, pss);
    let at = changed.find("<ds:SignatureValue>").expect("a value") + "<ds:SignatureValue>".len();
    changed.replace_range(
        at..=at,
        if changed[at..].starts_with('A') {
            "B"
        } else {
            "A"
        },
    );
    assert_eq!(verify(&changed), Err(XmlSignatureError::SignatureDiffers));
}

/// RFC 4055 section 3.3's third case: a key whose certificate states `RSASSA-PSS-params` admits a
/// signature under those parameters — SHA-256, MGF1 over SHA-256, and a salt of at least 32 octets,
/// which `sha256-rsa-MGF1`'s 32 meets — and refuses `sha512-rsa-MGF1` even when the arithmetic
/// holds, because "all parameters in the signature structure algorithm identifier MUST match the
/// parameters in the key structure algorithm identifier except the saltLength field".
#[test]
fn a_key_restricted_to_parameters_admits_those_and_refuses_others() {
    let sha256 = Shape {
        pss: Some(Digest::Sha256),
        ..Shape::ANNEX_B
    };
    assert_eq!(
        verify(&signed_with(BODY, PSS_BOUND_KEY, sha256)),
        Ok(Verified {
            signer: PSS_BOUND_KEY.certificate()
        })
    );
    let sha512 = Shape {
        pss: Some(Digest::Sha512),
        ..Shape::ANNEX_B
    };
    let refused = verify(&signed_with(BODY, PSS_BOUND_KEY, sha512));
    assert!(
        matches!(&refused, Err(XmlSignatureError::Unsupported(why)) if why.contains("RFC 4055")),
        "{refused:?}"
    );
    // And the unrestricted key of the same scheme verifies the SHA-512 method, so the refusal
    // above is the restriction and not the method.
    assert!(verify(&signed_with(BODY, PSS_OPEN_KEY, sha512)).is_ok());
}
