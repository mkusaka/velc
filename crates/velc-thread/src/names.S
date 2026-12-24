.hidden __velc_child_start
.hidden __pthread_create
.hidden __pthread_join
.hidden __pthread_exit
.hidden __velc_self
.hidden __velc_equal
.hidden __velc_detach
.hidden __velc_tryjoin
.hidden __velc_timejoin
.weak pthread_self
.set pthread_self, __velc_self
.weak pthread_equal
.set pthread_equal, __velc_equal
.weak pthread_create
.set pthread_create, __pthread_create
.weak pthread_join
.set pthread_join, __pthread_join
.weak pthread_exit
.set pthread_exit, __pthread_exit
.weak pthread_detach
.set pthread_detach, __velc_detach
.weak pthread_tryjoin_np
.set pthread_tryjoin_np, __velc_tryjoin
.weak pthread_timedjoin_np
.set pthread_timedjoin_np, __velc_timejoin
.weak thrd_current
.set thrd_current, __velc_self
.weak thrd_equal
.set thrd_equal, __velc_equal
.weak thrd_detach
.set thrd_detach, __velc_detach
