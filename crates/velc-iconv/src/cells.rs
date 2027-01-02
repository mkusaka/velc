//! Places in the tables of the double-byte sets.
#![allow(clippy::manual_range_contains)] // Verus does not know `contains` of a range.
use vstd::prelude::*;
verus! {
/// A row and a column that both start at `low`.
pub fn grid(a:u8,b:u8,low:u8,rows:u8,columns:u8)->(r:Option<(usize,usize)>)
    ensures
        r.is_some()==(low<=a && low<=b && a-low<rows && b-low<columns),
        r.is_some() ==> r.unwrap().0==a-low && r.unwrap().1==b-low,
{
    if a>=low && b>=low && a-low<rows && b-low<columns {Some(((a-low) as usize,(b-low) as usize))} else {None}
}
/// JIS X 0208 rows 8 through 14 contain no characters.
pub fn jis_dense(row:usize)->(r:Option<usize>)
    ensures r==if row>=15 {Some((row-7) as usize)} else if row<8 {Some(row)} else {None},
{
    if row>=15 {Some(row-7)} else if row<8 {Some(row)} else {None}
}
/// Recover the wire row from the index used in the reverse table.
pub fn jis_original(row:u8)->(r:usize)
    ensures r==row as int+if row>=8 {7int}else{0int},
{
    row as usize+if row>=8 {7}else{0}
}
/// KS X 1001 rows 12 through 14 and row 40 contain no characters.
pub fn ksc_dense(row:usize)->(r:Option<usize>)
    ensures r==if row>40 {Some((row-4) as usize)} else if row==40 {None}
        else if row>=15 {Some((row-3) as usize)} else if row<12 {Some(row)} else {None},
{
    if row>40 {Some(row-4)} else if row==40 {None}
    else if row>=15 {Some(row-3)} else if row<12 {Some(row)} else {None}
}
/// The bytes of a cell of JIS X 0208 in Shift_JIS.
pub open spec fn sjis(row:int,column:int)->(int,int) {
    (row/2+if row<62 {129int} else {193int},
     if row%2==1 {column+159} else if column<63 {column+64} else {column+65})
}
pub fn sjis_cell(a:u8,b:u8)->(r:Option<(usize,usize)>)
    ensures
        r.is_some() ==> r.unwrap().0<84 && r.unwrap().1<94 && sjis(r.unwrap().0 as int,r.unwrap().1 as int)==(a as int,b as int),
        r.is_none() ==> forall|row:int,column:int| 0<=row<84 && 0<=column<94 ==> #[trigger] sjis(row,column)!=(a as int,b as int),
{
    let half=if 129<=a && a<=159 {a-129} else if 224<=a && a<=239 {a-193} else {return None;};
    let (odd,column)=if 64<=b && b<=158 {
        if b==127 {return None;}
        (0,if b<127 {b-64} else {b-65})
    } else if 159<=b && b<=252 {(1,b-159)} else {return None;};
    let row=half*2+odd;
    if row<84 {Some((row as usize,column as usize))} else {None}
}
pub fn sjis_bytes(row:u8,column:u8)->(r:(u8,u8))
    requires row<84,column<94,
    ensures (r.0 as int,r.1 as int)==sjis(row as int,column as int),
{
    (row/2+if row<62 {129} else {193},
     if row%2==1 {column+159} else if column<63 {column+64} else {column+65})
}
/// The set that an escape sequence of ISO-2022-JP selects.
pub fn shift_set(a:u8,b:u8)->(r:Option<u8>)
    ensures
        a==40 && b==66 ==> r==Some(0u8), a==40 && b==74 ==> r==Some(1u8), a==40 && b==73 ==> r==Some(4u8),
        a==36 && b==64 ==> r==Some(2u8), a==36 && b==66 ==> r==Some(3u8),
        r.is_some() ==> r.unwrap()<=4 && (a==40 && (b==66||b==73||b==74) || a==36 && (b==64||b==66)),
{
    if a==40 {
        if b==66 {Some(0)} else if b==74 {Some(1)} else if b==73 {Some(4)} else {None}
    } else if a==36 {
        if b==64 {Some(2)} else if b==66 {Some(3)} else {None}
    } else {None}
}
/// The character of a byte in the set of the narrow kana.
pub fn kana(a:u8)->(r:Option<u32>)
    requires a<128,
    ensures r==if 0x60<=a<0x7f {None} else if 0x21<=a<0x7f {Some((a+0xff40) as u32)} else {Some(a as u32)},
{
    if a>=0x60 && a<0x7f {None} else if a>=0x21 && a<0x7f {Some(a as u32+0xff40)} else {Some(a as u32)}
}
/// The byte in this set of a narrow kana.
pub fn half_kana(c:u32)->(r:Option<u8>)
    ensures r.is_some()==(0xff61<=c<=0xff9f), r.is_some() ==> 0x21<=r.unwrap()<=0x5f && r.unwrap()+0xff40==c,
{
    if c>=0xff61 && c<=0xff9f {Some((c-0xff40) as u8)} else {None}
}
/// The column of a second byte of Big5: 0x40 to 0x7e, then 0xa1 to 0xfe.
pub fn big5_column(b:u8)->(r:Option<usize>)
    ensures
        r.is_some()==(0x40<=b<0x7f || 0xa1<=b<0xff),
        r.is_some() ==> r.unwrap()<157 && r.unwrap()==if b<0x7f {b-0x40} else {b-0x62},
{
    if b>=0x40 && b<0x7f {Some((b-0x40) as usize)} else if b>=0xa1 && b<0xff {Some((b-0x62) as usize)} else {None}
}
/// The row of the Hong Kong characters, around those of Big5, and the number of the cell.
pub fn hkscs_cell(a:u8,column:usize)->(r:Option<(usize,usize)>)
    requires column<157, !(0xa1<=a<0xfa),
    ensures
        r.is_some()==(0x87<=a<0xff),
        r.is_some() ==> r.unwrap().0<31 && r.unwrap().0==(if a<0xa1 {a-0x87} else {a-0xe0})
            && r.unwrap().1==r.unwrap().0*157+column && r.unwrap().1/16<305,
{
    if a<0x87 || a==0xff {return None;}
    let row=if a<0xa1 {(a-0x87) as usize} else {(a-0xe0) as usize};
    Some((row,row*157+column))
}
/// The number of a syllable outside of KS X 1001 in the extended set.
pub fn hangul(a:u8,b:u8)->(r:Option<u32>)
    ensures r.is_some() ==> r.unwrap()<8822+94 && 0x81<=a<=0xc6,
{
    if a<0x81 || a>0xc6 || a==0xc6 && b>0x52 {return None;}
    let row=(a-0x81) as u32;
    let column=if b>=65 && b<=90 {b as u32-65} else if b>=97 && b<=122 {b as u32-97+26}
        else if b>=0x81 && b<0xff {b as u32-0x81+52} else {return None;};
    if row<0x20 {Some(178*row+column)} else {Some(178*0x20+84*(row-0x20)+column)}
}
/// The column of a second byte of the two-byte part of GB 18030.
pub fn gb_column(b:u8)->(r:Option<usize>)
    ensures
        r.is_some()==(0x40<=b<0xff && b!=127),
        r.is_some() ==> r.unwrap()<190 && r.unwrap()==if b<127 {b-0x40} else {b-0x41},
{
    if b<0x40 || b==127 || b==0xff {None} else if b<127 {Some((b-0x40) as usize)} else {Some((b-0x41) as usize)}
}
/// Characters of four bytes: the number among those of the basic plane, or the
/// character itself.
pub enum Linear {
    Basic(u32),
    Other(u32),
}
pub open spec fn gb_number(s:[u8;4])->int {
    (((s[0]-0x81)*10+(s[1]-48))*126+(s[2]-0x81))*10+(s[3]-48)
}
pub fn gb_linear(s:[u8;4])->(r:Option<Linear>)
    requires 0x81<=s[0]<0xff, 48<=s[1]<=57,
    ensures
        match r {
            Some(Linear::Basic(n)) => n==gb_number(s) && n<39420,
            Some(Linear::Other(c)) => c==gb_number(s)-189000+0x10000 && 0x10000<=c<0x110000,
            None => !(0x81<=s[2]<=0xff && 48<=s[3]<=57) || 39420<=gb_number(s)<189000 || gb_number(s)>=189000+0x100000,
        },
{
    if s[2]<0x81 || s[3]<48 || s[3]>57 {return None;}
    let n=(((s[0]-0x81) as u32*10+(s[1]-48) as u32)*126+(s[2]-0x81) as u32)*10+(s[3]-48) as u32;
    // musl gives other characters after U+D7FF: it does not leave out the
    // surrogates, and takes the last part for more of the first.
    if n<39420 {Some(Linear::Basic(n))}
    else if n<189000 || n>=189000+0x100000 {None}
    else {Some(Linear::Other(n-189000+0x10000))}
}
}
