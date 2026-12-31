"""Projections of verified allocator routing and cache-index arithmetic."""

ROWS = {
    ("velc-alloc", "pool_logic", "route"): (
        "ensures match r {\n        Some(i) => i < 9 && i == class_index(size) && size <= capacity_for(i as int)\n"
        "            && (i > 0 ==> size > capacity_for(i as int - 1)),\n        None => size > 4096,\n    }",
        "match r { Some(i) => i < 9 && Some(i) == expected && size <= (16usize << i) "
        "&& (i == 0 || size > (16usize << (i-1))), None => size > 4096 }",
        "4096 => Some(8)", "4096 => Some(7)"),
    ("velc-alloc", "pool_logic", "bank_index"): (
        "requires hot<count,step<count,(count==32 || count==128)\n"
        "    ensures r<count, r as int==(hot as int+step as int) % count as int",
        "r < count && r == (hot + step) % count", "if x<count{x}else{x-count}", "if x<=count{x}else{x-count}"),
    ("velc-alloc", "pool_logic", "hint_word"): (
        "requires bank<128\n ensures r<256, r%128==bank, (r>=128)==(previous>=128),",
        "r < 256 && r % 128 == bank && (r >= 128) == (previous >= 128)",
        "if previous>=128 {128+bank} else {bank}", "if previous == 128 {128+bank} else {bank}"),
    ("velc-alloc", "pool_logic", "recycle_depth"): (
        "requires i<5,\n ensures 4<=r<=64, r==recycle_limit(i as int),",
        "(4..=64).contains(&r) && r == [64, 64, 8, 32, 4][i]", "2=>8", "2=>4"),
    ("velc-alloc", "pool_logic", "recycle_index"): (
        "requires lane<8, 4<=depth<=64, step<depth,\n ensures j<depth,\n"
        "         j==if depth>=8 && step<8 {(lane+step)%8} else if step<4 {(lane+step)%4} else {step as int},",
        "j < depth && j == if depth >= 8 && step < 8 { (lane + step) % 8 } "
        "else if step < 4 { (lane + step) % 4 } else { step }",
        "depth>=8 && step<8", "depth>8 && step<8"),
    ("velc-alloc", "pool_logic", "recycle_slot"): (
        "ensures r==match n {8192=>Some(0usize),20480=>Some(1usize),69632=>Some(2usize),\n"
        "                     36864=>Some(3usize),135168=>Some(4usize),_=>None},\n"
        "   r.is_some() ==> r.unwrap()<5 && recycle_extent(r.unwrap() as int)==n",
        "r == expected", "69632=>Some(2)", "69632=>Some(3)"),
    ("velc-alloc", "pool_logic", "recycle_publish"): (
        "ensures r.is_some() <==> data as int==base as int+32 &&\n"
        "                      (len==8192 || len==20480 || len==69632 || len==36864 || len==135168),\n"
        "   r.is_some() ==> r.unwrap()<5 && recycle_extent(r.unwrap() as int)==len &&\n"
        "                      data%16==base%16",
        "r == expected && (r.is_none() || data % 16 == base % 16)",
        "data.checked_sub(base)!=Some(32)", "data.checked_sub(base)!=Some(31)"),
}
HELPERS = {
    ("velc-alloc", "pool_logic"): ("capacity_for class_index recycle_limit recycle_extent",
                                  "e711e66312e9a882709597130e71cbf7282ac877ff3993aa75046c451285ff24"),
}
