import Foundation
import Network

/// DNS wire format for DNS over HTTPS (RFC 1035, RFC 8484), the part Secure DNS needs: one question
/// out, A or AAAA records back (Android `DohClient.question` and `answers`).
enum DnsMessage {
    static let typeA: UInt16 = 1
    static let typeAAAA: UInt16 = 28

    /// One question for `host`, ID 0 (RFC 8484 §4.1), recursion desired.
    static func query(host: String, type: UInt16) -> Data {
        var out = Data([0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0])
        let name = host.hasSuffix(".") ? String(host.dropLast()) : host
        for label in name.split(separator: ".", omittingEmptySubsequences: false) {
            let bytes = Array(label.utf8.prefix(63))
            out.append(UInt8(bytes.count))
            out.append(contentsOf: bytes)
        }
        out.append(contentsOf: [0, UInt8(type >> 8), UInt8(type & 0xff), 0, 1])
        return out
    }

    /// The `type` records of a response as IP literals, with their smallest TTL (60 when there
    /// is none). Nil for a server failure (SERVFAIL, REFUSED) or a message that ends too early.
    static func answers(_ message: Data, type: UInt16) -> (addresses: [String], ttl: Int)? {
        let msg = [UInt8](message)
        func u16(_ i: Int) -> Int? {
            guard i >= 0, i + 1 < msg.count else { return nil }
            return Int(msg[i]) << 8 | Int(msg[i + 1])
        }
        func skipName(_ start: Int) -> Int? {
            var i = start
            while i < msg.count {
                let len = Int(msg[i])
                if len == 0 { return i + 1 }
                if len & 0xc0 == 0xc0 { return i + 2 }
                i += len + 1
            }
            return nil
        }
        guard msg.count >= 12 else { return nil }
        let rcode = msg[3] & 0x0f
        if rcode == 2 || rcode == 5 { return nil }
        guard let questions = u16(4), let count = u16(6) else { return nil }
        var i = 12
        for _ in 0..<questions {
            guard let end = skipName(i) else { return nil }
            i = end + 4
        }
        var addresses: [String] = []
        var ttl = Int.max
        for _ in 0..<count {
            guard let end = skipName(i), let rType = u16(end), let hi = u16(end + 4), let lo = u16(end + 6),
                  let len = u16(end + 8) else { return nil }
            let start = end + 10
            guard start + len <= msg.count else { return nil }
            let data = Data(msg[start..<start + len])
            if rType == Int(type), type == typeA, len == 4, let ip = IPv4Address(data) {
                addresses.append("\(ip)")
                ttl = min(ttl, hi << 16 | lo)
            } else if rType == Int(type), type == typeAAAA, len == 16, let ip = IPv6Address(data) {
                addresses.append("\(ip)")
                ttl = min(ttl, hi << 16 | lo)
            }
            i = start + len
        }
        return (addresses, ttl == Int.max ? 60 : ttl)
    }
}
