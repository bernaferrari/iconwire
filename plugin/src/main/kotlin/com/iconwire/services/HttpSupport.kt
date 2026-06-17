package com.iconwire.services

import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.time.Duration

object HttpSupport {
    private val client: HttpClient = HttpClient.newBuilder()
        .connectTimeout(Duration.ofSeconds(15))
        .followRedirects(HttpClient.Redirect.NORMAL)
        .build()

    fun get(url: String, headers: Map<String, String> = emptyMap()): HttpResult {
        val response = client.send(buildRequest(url, headers), HttpResponse.BodyHandlers.ofString())
        return HttpResult(response.statusCode(), response.body())
    }

    fun getBytes(url: String, headers: Map<String, String> = emptyMap()): ByteArray? {
        val response = client.send(buildRequest(url, headers), HttpResponse.BodyHandlers.ofByteArray())
        return if (response.statusCode() == 200) response.body() else null
    }

    private fun buildRequest(url: String, headers: Map<String, String>): HttpRequest {
        val builder = HttpRequest.newBuilder()
            .uri(URI.create(url))
            .timeout(Duration.ofSeconds(60))
            .GET()
        headers.forEach { (key, value) -> builder.header(key, value) }
        return builder.build()
    }
}

data class HttpResult(val statusCode: Int, val body: String)