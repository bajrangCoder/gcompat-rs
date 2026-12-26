/* Prints the sizes, field offsets and constants that cross the libc boundary.
 * Compiled once against glibc's headers and once against musl's; every line
 * that differs is something a glibc program and musl disagree about.
 * Only public headers are used. See abi/README.md. */
#define _GNU_SOURCE
#include <aio.h>
#include <arpa/inet.h>
#include <dirent.h>
#include <dlfcn.h>
#include <elf.h>
#include <errno.h>
#include <fcntl.h>
#include <fenv.h>
#include <fnmatch.h>
#include <ftw.h>
#include <getopt.h>
#include <glob.h>
#include <grp.h>
#include <ifaddrs.h>
#include <langinfo.h>
#include <limits.h>
#include <link.h>
#include <locale.h>
#include <malloc.h>
#include <math.h>
#include <mntent.h>
#include <mqueue.h>
#include <net/if.h>
#include <netdb.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <pthread.h>
#include <pty.h>
#include <pwd.h>
#include <regex.h>
#include <resolv.h>
#include <sched.h>
#include <search.h>
#include <semaphore.h>
#include <setjmp.h>
#include <shadow.h>
#include <signal.h>
#include <spawn.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/acct.h>
#include <sys/epoll.h>
#include <sys/ipc.h>
#include <sys/mman.h>
#include <sys/msg.h>
#include <sys/param.h>
#include <sys/ptrace.h>
#include <sys/resource.h>
#include <sys/sem.h>
#include <sys/shm.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/statfs.h>
#include <sys/statvfs.h>
#include <sys/sysinfo.h>
#include <sys/time.h>
#include <sys/times.h>
#include <sys/timex.h>
#include <sys/uio.h>
#include <sys/un.h>
#include <sys/utsname.h>
#include <sys/wait.h>
#include <syslog.h>
#include <termios.h>
#include <time.h>
#include <ucontext.h>
#include <unistd.h>
#include <utime.h>
#include <utmp.h>
#include <utmpx.h>
#include <wchar.h>
#include <wctype.h>

#ifdef __GLIBC__
#include <aliases.h>
#include <argp.h>
#include <arpa/nameser.h>
#include <fstab.h>
#include <fts.h>
#include <gshadow.h>
#include <obstack.h>
#include <printf.h>
#include <rpc/netdb.h>
#include <ttyent.h>
#endif

#define T(t) printf("size " #t " %zu align %zu\n", sizeof(t), _Alignof(t))
#define F(t, f) printf("field " #t "." #f " %zu %zu\n", offsetof(t, f), sizeof(((t *)0)->f))
#define C(c) printf("const " #c " %lld\n", (long long)(c))
#define X(c) printf("const " #c " absent\n")

int main(void)
{
	T(int); T(long); T(void *); T(size_t); T(wchar_t); T(wint_t); T(time_t); T(off_t); T(ino_t);
	T(dev_t); T(mode_t); T(nlink_t); T(blksize_t); T(blkcnt_t); T(clock_t); T(socklen_t);
	T(suseconds_t); T(rlim_t); T(fsblkcnt_t); T(long double); T(max_align_t); T(id_t); T(key_t);

	T(pthread_t); T(pthread_attr_t); T(pthread_mutex_t); T(pthread_mutexattr_t); T(pthread_cond_t);
	T(pthread_condattr_t); T(pthread_rwlock_t); T(pthread_rwlockattr_t); T(pthread_barrier_t);
	T(pthread_barrierattr_t); T(pthread_spinlock_t); T(pthread_once_t); T(pthread_key_t); T(sem_t);
	T(cpu_set_t); T(sigset_t); T(jmp_buf); T(sigjmp_buf); T(fpos_t); T(fenv_t); T(fexcept_t); T(mbstate_t); T(wctype_t); T(wctrans_t);
	T(posix_spawnattr_t); T(posix_spawn_file_actions_t); T(struct sched_param);
	T(regoff_t); T(regmatch_t); F(regmatch_t, rm_so); F(regmatch_t, rm_eo);
	T(regex_t); F(regex_t, re_nsub);
	T(glob_t); F(glob_t, gl_pathc); F(glob_t, gl_pathv); F(glob_t, gl_offs);
	T(struct stat); F(struct stat, st_mode); F(struct stat, st_size); F(struct stat, st_mtim); F(struct stat, st_ino);
	T(struct statfs); F(struct statfs, f_bsize); F(struct statfs, f_namelen); F(struct statfs, f_flags);
	T(struct statvfs); F(struct statvfs, f_bsize); F(struct statvfs, f_fsid); F(struct statvfs, f_flag); F(struct statvfs, f_namemax);
	T(struct dirent); F(struct dirent, d_name); F(struct dirent, d_type);
	T(struct sigaction); F(struct sigaction, sa_mask); F(struct sigaction, sa_flags); F(struct sigaction, sa_restorer);
	T(siginfo_t); F(siginfo_t, si_code); F(siginfo_t, si_pid); F(siginfo_t, si_addr); F(siginfo_t, si_value); F(siginfo_t, si_status);
	T(struct sigevent); F(struct sigevent, sigev_value); F(struct sigevent, sigev_signo); F(struct sigevent, sigev_notify); F(struct sigevent, sigev_notify_function);
	T(stack_t); T(ucontext_t); F(ucontext_t, uc_sigmask); F(ucontext_t, uc_mcontext); T(mcontext_t);
#ifdef __aarch64__
	F(mcontext_t, sp); F(mcontext_t, pc); F(mcontext_t, pstate);
#endif

	T(struct aiocb); F(struct aiocb, aio_buf); F(struct aiocb, aio_nbytes); F(struct aiocb, aio_sigevent); F(struct aiocb, aio_offset); F(struct aiocb, aio_reqprio);
	T(struct addrinfo); F(struct addrinfo, ai_addr); F(struct addrinfo, ai_canonname); F(struct addrinfo, ai_next);
	T(struct hostent); T(struct servent); T(struct protoent); T(struct netent); F(struct netent, n_net);
	T(struct passwd); F(struct passwd, pw_shell); T(struct group); T(struct spwd);
	T(struct tm); F(struct tm, tm_gmtoff); T(struct timeval); T(struct timespec); T(struct itimerspec);
	T(struct timex); F(struct timex, time); F(struct timex, tai);
	T(struct lconv); F(struct lconv, int_frac_digits); F(struct lconv, int_n_sign_posn);
	T(struct msghdr); F(struct msghdr, msg_iovlen); F(struct msghdr, msg_controllen); F(struct msghdr, msg_flags);
	T(struct cmsghdr); F(struct cmsghdr, cmsg_level); T(struct mmsghdr);
	T(struct sockaddr_storage); T(struct sockaddr_un); T(struct ifaddrs); T(struct if_nameindex);
	T(struct termios); F(struct termios, c_cc); F(struct termios, c_line);
	T(struct utsname); T(struct rusage); T(struct rlimit); T(struct tms); T(struct utimbuf);
	T(struct sysinfo); F(struct sysinfo, mem_unit); T(struct epoll_event); T(struct pollfd);
	T(struct ipc_perm); F(struct ipc_perm, mode); T(struct shmid_ds); F(struct shmid_ds, shm_segsz); F(struct shmid_ds, shm_nattch);
	T(struct msqid_ds); F(struct msqid_ds, msg_qnum); T(struct semid_ds); F(struct semid_ds, sem_nsems);
	T(struct mq_attr); T(struct mntent); T(struct option); T(struct FTW); T(ENTRY); T(struct hsearch_data);
	T(struct utmpx); F(struct utmpx, ut_pid); F(struct utmpx, ut_user); F(struct utmpx, ut_host); F(struct utmpx, ut_session); F(struct utmpx, ut_tv); F(struct utmpx, ut_addr_v6);
	T(struct dl_phdr_info); T(Dl_info); T(struct link_map); T(struct r_debug);
	T(struct __res_state); F(struct __res_state, options); F(struct __res_state, nsaddr_list); F(struct __res_state, dnsrch); F(struct __res_state, _u);
	T(struct tcp_info); T(cookie_io_functions_t); T(div_t); T(ldiv_t); T(lldiv_t);

	C(BUFSIZ); C(FOPEN_MAX); C(FILENAME_MAX); C(L_tmpnam); C(TMP_MAX); C(EOF); C(RAND_MAX); C(MB_LEN_MAX);
	C(PTHREAD_STACK_MIN); C(PTHREAD_KEYS_MAX); C(PTHREAD_DESTRUCTOR_ITERATIONS); C(NSIG); C(CPU_SETSIZE); C(FD_SETSIZE);
	C(PTHREAD_CREATE_DETACHED); C(PTHREAD_MUTEX_NORMAL); C(PTHREAD_MUTEX_RECURSIVE); C(PTHREAD_MUTEX_ERRORCHECK);
	C(PTHREAD_PROCESS_SHARED); C(PTHREAD_PRIO_INHERIT); C(PTHREAD_CANCEL_DISABLE); C(PTHREAD_CANCEL_ASYNCHRONOUS); C(PTHREAD_BARRIER_SERIAL_THREAD);
	C(PTHREAD_CANCELED); C(PTHREAD_MUTEX_ROBUST); C(PTHREAD_INHERIT_SCHED); C(PTHREAD_SCOPE_SYSTEM);
	C(RTLD_LAZY); C(RTLD_NOW); C(RTLD_GLOBAL); C(RTLD_NOLOAD); C(RTLD_NODELETE); C(RTLD_NEXT); C(RTLD_DI_LINKMAP);
	C(LC_CTYPE); C(LC_NUMERIC); C(LC_TIME); C(LC_COLLATE); C(LC_MONETARY); C(LC_MESSAGES); C(LC_ALL); C(LC_ALL_MASK); C(LC_GLOBAL_LOCALE);
	C(CODESET); C(RADIXCHAR); C(THOUSEP); C(YESEXPR); C(NOEXPR); C(CRNCYSTR); C(ABDAY_1); C(DAY_1); C(ABMON_1); C(MON_1); C(AM_STR); C(D_T_FMT); C(D_FMT); C(T_FMT); C(T_FMT_AMPM); C(ERA); C(ALT_DIGITS);
	C(GLOB_ERR); C(GLOB_MARK); C(GLOB_NOSORT); C(GLOB_DOOFFS); C(GLOB_NOCHECK); C(GLOB_APPEND); C(GLOB_NOESCAPE); C(GLOB_PERIOD); C(GLOB_TILDE); C(GLOB_TILDE_CHECK); C(GLOB_NOSPACE); C(GLOB_ABORTED); C(GLOB_NOMATCH);
	C(FNM_PATHNAME); C(FNM_NOESCAPE); C(FNM_PERIOD); C(FNM_LEADING_DIR); C(FNM_CASEFOLD); C(FNM_NOMATCH);
	C(FTW_F); C(FTW_D); C(FTW_DNR); C(FTW_NS); C(FTW_SL); C(FTW_DP); C(FTW_SLN); C(FTW_PHYS); C(FTW_MOUNT); C(FTW_CHDIR); C(FTW_DEPTH);
	C(REG_EXTENDED); C(REG_ICASE); C(REG_NEWLINE); C(REG_NOSUB); C(REG_NOTBOL); C(REG_NOTEOL); C(REG_NOMATCH); C(REG_BADPAT); C(REG_ESPACE); C(REG_BADRPT);
	C(AI_PASSIVE); C(AI_CANONNAME); C(AI_NUMERICHOST); C(AI_V4MAPPED); C(AI_ALL); C(AI_ADDRCONFIG); C(AI_NUMERICSERV);
	C(NI_NUMERICHOST); C(NI_NUMERICSERV); C(NI_NOFQDN); C(NI_NAMEREQD); C(NI_DGRAM); C(NI_MAXHOST); C(NI_MAXSERV);
	C(EAI_AGAIN); C(EAI_BADFLAGS); C(EAI_FAIL); C(EAI_FAMILY); C(EAI_MEMORY); C(EAI_NONAME); C(EAI_SERVICE); C(EAI_SOCKTYPE); C(EAI_SYSTEM); C(EAI_OVERFLOW);
	C(POSIX_SPAWN_RESETIDS); C(POSIX_SPAWN_SETPGROUP); C(POSIX_SPAWN_SETSIGDEF); C(POSIX_SPAWN_SETSIGMASK); C(POSIX_SPAWN_SETSCHEDPARAM); C(POSIX_SPAWN_SETSCHEDULER); C(POSIX_SPAWN_USEVFORK); C(POSIX_SPAWN_SETSID);
	C(SIGRTMIN); C(SIGRTMAX); C(SIGEV_SIGNAL); C(SIGEV_NONE); C(SIGEV_THREAD); C(SIGEV_THREAD_ID); C(MINSIGSTKSZ); C(SIGSTKSZ); C(SIG_BLOCK);
	C(O_CREAT); C(O_EXCL); C(O_NOCTTY); C(O_TRUNC); C(O_APPEND); C(O_NONBLOCK); C(O_DSYNC); C(O_SYNC); C(O_DIRECTORY); C(O_NOFOLLOW); C(O_CLOEXEC); C(O_DIRECT); C(O_LARGEFILE); C(O_TMPFILE); C(O_PATH); C(O_ASYNC);
	C(F_GETLK); C(F_SETLK); C(F_SETLKW); C(F_OFD_GETLK); C(F_OFD_SETLK); C(F_DUPFD_CLOEXEC); C(F_GETOWN_EX);
	C(_SC_ARG_MAX); C(_SC_CHILD_MAX); C(_SC_CLK_TCK); C(_SC_OPEN_MAX); C(_SC_PAGESIZE); C(_SC_IOV_MAX); C(_SC_NPROCESSORS_CONF); C(_SC_NPROCESSORS_ONLN); C(_SC_PHYS_PAGES); C(_SC_AVPHYS_PAGES);
	C(_SC_GETPW_R_SIZE_MAX); C(_SC_GETGR_R_SIZE_MAX); C(_SC_THREAD_STACK_MIN); C(_SC_HOST_NAME_MAX); C(_SC_SYMLOOP_MAX); C(_SC_MONOTONIC_CLOCK); C(_SC_MINSIGSTKSZ); C(_SC_SIGSTKSZ); C(_SC_NGROUPS_MAX); C(_SC_LINE_MAX);
	C(_CS_PATH); C(_PC_NAME_MAX); C(_PC_PATH_MAX); C(_PC_PIPE_BUF);
	C(EDEADLK); C(ENOTSUP); C(EOVERFLOW); C(EILSEQ); C(ETIMEDOUT); C(EWOULDBLOCK); C(LOG_PERROR); C(LOG_AUTHPRIV);
	C(P_ALL); C(WNOHANG); C(WCONTINUED); C(CLONE_NEWUSER); C(SCHED_BATCH);
	C(MSG_NOSIGNAL); C(MSG_CMSG_CLOEXEC); C(SOCK_CLOEXEC); C(SOCK_NONBLOCK); C(SO_REUSEPORT); C(SO_PEERCRED); C(SO_RCVTIMEO);
	 C(RUSAGE_THREAD); C(RLIM_INFINITY); C(RLIMIT_NOFILE); C(RLIMIT_RTPRIO); C(EMPTY); C(USER_PROCESS); C(LOGIN_PROCESS); C(DEAD_PROCESS);
	C(IPC_STAT); C(TCSAFLUSH); C(NCCS); C(B115200); C(B4000000); C(VMIN); C(VTIME); C(RES_INIT); C(RES_USEVC); C(RES_DEFAULT);
	C(FP_ILOGB0); C(FP_ILOGBNAN); C(FP_SUBNORMAL); C(FP_NORMAL);
#ifdef __GLIBC__
	T(femode_t); C(FP_LLOGB0); C(FP_LLOGBNAN); C(FP_INT_UPWARD); C(FP_INT_DOWNWARD); C(FP_INT_TOWARDZERO); C(FP_INT_TONEARESTFROMZERO); C(FP_INT_TONEAREST);
	T(struct aliasent); F(struct aliasent, alias_members); F(struct aliasent, alias_local); T(struct rpcent); F(struct rpcent, r_number);
	T(struct sgrp); F(struct sgrp, sg_adm); T(struct fstab); F(struct fstab, fs_freq); T(struct ttyent); F(struct ttyent, ty_status); F(struct ttyent, ty_comment);
	T(struct ntptimeval); F(struct ntptimeval, tai); T(struct aioinit); T(struct utmp); F(struct utmp, ut_line);
	T(ns_msg); F(ns_msg, _sect); F(ns_msg, _msg_ptr); T(ns_rr); F(ns_rr, ttl); F(ns_rr, rdata); T(struct group_req); T(struct group_filter); F(struct group_filter, gf_slist); T(struct ip_msfilter); F(struct ip_msfilter, imsf_slist);
	T(struct mallinfo); T(struct mallinfo2); T(struct random_data); T(struct drand48_data);
	T(struct dl_find_object); F(struct dl_find_object, dlfo_eh_frame);
	T(struct obstack); F(struct obstack, object_base); F(struct obstack, alignment_mask); F(struct obstack, extra_arg);
	T(struct gaicb); F(struct gaicb, ar_result); T(FTS); T(FTSENT); F(FTSENT, fts_name); F(FTSENT, fts_statp); F(FTSENT, fts_info); F(FTSENT, fts_ino);
	T(struct argp); T(struct argp_option); T(struct argp_state); T(struct argp_child); F(struct argp_state, pstate); F(struct argp_state, name);
	T(struct printf_info); T(struct re_pattern_buffer); F(struct re_pattern_buffer, fastmap); F(struct re_pattern_buffer, translate); F(struct re_pattern_buffer, re_nsub); T(struct re_registers); T(struct __locale_struct); F(struct __locale_struct, __ctype_b); F(struct __locale_struct, __names); C(FNM_EXTMATCH);
#endif
	return 0;
}
