package vn.stacloud.build;

import java.io.IOException;
import java.net.ProtocolFamily;
import java.net.StandardProtocolFamily;
import java.nio.channels.Pipe;
import java.nio.channels.Selector;
import java.nio.channels.ServerSocketChannel;
import java.nio.channels.SocketChannel;

/** Build-only Windows workaround: let OpenJDK's PipeImpl use its TCP fallback. */
public final class StaTcpSelectorProvider extends sun.nio.ch.WEPollSelectorProvider {
    @Override
    public ServerSocketChannel openServerSocketChannel(ProtocolFamily family) throws IOException {
        if (family == StandardProtocolFamily.UNIX) {
            throw new UnsupportedOperationException("Use OpenJDK's TCP pipe fallback on this host");
        }
        return super.openServerSocketChannel(family);
    }

    @Override
    public SocketChannel openSocketChannel(ProtocolFamily family) throws IOException {
        if (family == StandardProtocolFamily.UNIX) {
            throw new UnsupportedOperationException("Use OpenJDK's TCP pipe fallback on this host");
        }
        return super.openSocketChannel(family);
    }

    public static void main(String[] arguments) throws IOException {
        try (Selector selector = Selector.open(); Pipe.SourceChannel source = Pipe.open().source()) {
            System.out.println("Java selector and local TCP pipe opened successfully.");
        }
    }
}
