pub fn f() { let tracked t = Token::new(3); spend(Tracked(t), Ghost(3)); spend(Tracked(t), Ghost(3)); }
