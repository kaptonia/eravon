package com.kaptonia.eravon.app

import org.junit.Assert.assertEquals
import org.junit.Test

class ShipLayoutTest {
    private fun rows(vararg f: String, listed: Set<String> = emptySet()) = ShipLayout.spans(f.map { it to (it in listed) }).joinToString(" ") { it.first + it.second }

    @Test
    fun two_short_fields_side_by_side_share_a_line_and_one_with_a_list_stands_alone() {
        assertEquals("name2 region2 city1 district1 line12 line22 postcode2 note2", rows("name", "region", "city", "district", "line1", "line2", "postcode", "note", listed = setOf("region")))
        assertEquals("line12 postcode1 city1 note2", rows("line1", "postcode", "city", "note"))
        assertEquals("city1 region1 postcode2", rows("city", "region", "postcode"))
        assertEquals("a list keeps the whole width wherever it falls", "city2 region2 postcode2", rows("city", "region", "postcode", listed = setOf("region")))
    }
}
