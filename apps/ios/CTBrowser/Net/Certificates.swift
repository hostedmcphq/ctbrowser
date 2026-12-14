import Foundation
import Security

/// What the page info sheet shows of a site's certificate (§3.7, Android `SslCertificate`).
enum Certificates {
    /// The leaf's subject, the next certificate's subject, and the leaf's end date (iOS 18 and
    /// later; nil before).
    static func summary(_ trust: SecTrust) -> (issuedTo: String, issuedBy: String?, validUntil: Date?) {
        let chain = (SecTrustCopyCertificateChain(trust) as? [SecCertificate]) ?? []
        let leaf = chain.first
        let issuedTo = leaf.flatMap { SecCertificateCopySubjectSummary($0) as String? } ?? ""
        let issuedBy = chain.count > 1 ? SecCertificateCopySubjectSummary(chain[1]) as String? : nil
        var validUntil: Date?
        if #available(iOS 18.0, *), let leaf { validUntil = SecCertificateCopyNotValidAfterDate(leaf) as Date? }
        return (issuedTo, issuedBy, validUntil)
    }
}
