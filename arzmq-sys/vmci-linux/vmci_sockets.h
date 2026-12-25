#ifndef ARZMQ_VMCI_SOCKETS_H_
#define ARZMQ_VMCI_SOCKETS_H_

#include <fcntl.h>
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <unistd.h>

#include <linux/vm_sockets.h>

#ifndef VMADDR_CID_ANY
/* libzmq includes the kernel header under renamed identifiers if vsock is
 * enabled as well, so the names vmci expects have to be recreated. */
#define VMADDR_CID_ANY (-1U)
#define VMADDR_PORT_ANY (-1U)
struct sockaddr_vm : linux_sockaddr_vm
{
};
#endif

#define SO_VMCI_BUFFER_SIZE SO_VM_SOCKETS_BUFFER_SIZE
#define SO_VMCI_CONNECT_TIMEOUT SO_VM_SOCKETS_CONNECT_TIMEOUT

/* AF_VSOCK has a fixed value in the kernel, so no descriptor is kept open. */
static inline int
VMCISock_GetAFValueFd (int *out_fd)
{
    *out_fd = -1;
    return AF_VSOCK;
}

static inline void
VMCISock_ReleaseAFValueFd (int fd)
{
    if (fd != -1)
        close (fd);
}

static inline unsigned int
VMCISock_GetLocalCID (void)
{
    unsigned int cid = VMADDR_CID_ANY;
    int fd = open ("/dev/vsock", O_RDONLY);

    if (fd == -1)
        return VMADDR_CID_ANY;

    if (ioctl (fd, IOCTL_VM_SOCKETS_GET_LOCAL_CID, &cid) < 0)
        cid = VMADDR_CID_ANY;

    close (fd);
    return cid;
}

#endif
