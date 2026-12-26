package com.vanwaaij.dunlin.ui.screens

import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.backend.BackendResult
import com.vanwaaij.dunlin.backend.fake.FakeBackend
import com.vanwaaij.dunlin.domain.SearchResults
import kotlinx.coroutines.CompletableDeferred

/**
 * A [Backend] whose `search` answers only when the test lets it, so a reply that arrives
 * after a later query's own reply can be reproduced deterministically (D-9), delegating
 * everything else to [FakeBackend] so the interface stays satisfied without a second
 * hand-written stub.
 */
class ScriptedSearchBackend(private val inner: Backend = FakeBackend()) : Backend by inner {

    private val gates = mutableMapOf<String, CompletableDeferred<SearchResults>>()

    /** The gate [query]'s `search` call will suspend on until the test completes it. */
    fun gate(query: String): CompletableDeferred<SearchResults> =
        CompletableDeferred<SearchResults>().also { gates[query] = it }

    override suspend fun search(query: String): BackendResult<SearchResults> =
        BackendResult.Ok(gates.getValue(query).await())
}
