package com.ctbrowser

import java.net.InetAddress
import java.net.ServerSocket
import kotlin.concurrent.thread

/**
 * A tiny HTTP/1.1 server on loopback for fixture pages: path → (content type, body). A path
 * without a route gets 404 with an empty body; [statusOf] gives a route another status. The
 * headers of the last request to each path are in [headersOf] (names in lower case) before its
 * route runs.
 */
class FixtureServer(
    private val statusOf: (path: String) -> Int = { 200 },
    private val routes: (path: String) -> Pair<String, ByteArray>?,
) : AutoCloseable {
    private val socket = ServerSocket(0, 64, InetAddress.getByName("127.0.0.1"))
    private val seen = java.util.concurrent.CopyOnWriteArrayList<Pair<String, Map<String, String>>>()

    /** The headers of every request for [path] so far, the first one first. */
    fun requestsOf(path: String): List<Map<String, String>> = seen.filter { it.first == path }.map { it.second }

    fun headersOf(path: String): Map<String, String> = requestsOf(path).lastOrNull().orEmpty()

    /** `http://localhost:<port>/`: "localhost" so host rules (`localhost##…`) apply. */
    val base = "http://localhost:${socket.localPort}/"

    init {
        thread(isDaemon = true, name = "fixture-http") {
            while (!socket.isClosed) {
                val client = runCatching { socket.accept() }.getOrNull() ?: break
                thread(isDaemon = true) {
                    client.use { c ->
                        val reader = c.getInputStream().bufferedReader()
                        val line = reader.readLine() ?: return@use
                        val path = line.split(' ').getOrNull(1)?.substringBefore('?') ?: "/"
                        val headers = HashMap<String, String>()
                        while (true) {
                            val h = reader.readLine() ?: break
                            if (h.isEmpty()) break
                            headers[h.substringBefore(':').trim().lowercase()] = h.substringAfter(':').trim()
                        }
                        seen += path to headers
                        val hit = routes(path)
                        val head = if (hit == null) "HTTP/1.1 404 Not Found\r\n" else "HTTP/1.1 ${statusOf(path)} Fixture\r\nContent-Type: ${hit.first}\r\n"
                        val body = hit?.second ?: ByteArray(0)
                        // A page that was left does not wait for its answer.
                        runCatching {
                            c.getOutputStream().apply {
                                write((head + "Content-Length: ${body.size}\r\nConnection: close\r\n\r\n").toByteArray())
                                write(body)
                                flush()
                            }
                        }
                    }
                }
            }
        }
    }

    override fun close() = socket.close()
}
